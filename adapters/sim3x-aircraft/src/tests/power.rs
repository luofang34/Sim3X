//! What becomes of the deck when the bus of its aeroplane goes dead, and when it is back.

use avionics_base::readings::{Amperes, Volts};
use sim3x_avionics::command::{AudioSwitch, RadioCommand, TunerId};
use sim3x_avionics::sensed::failures::{DisplayFailure, Failure};
use sim3x_avionics::suite::configuration::ConfigurationCommand;
use sim3x_avionics::suite::radios::{AUDIO_LAMPS, AudioLamp};
use sim3x_avionics::suite::selections::STANDARD_INHG;
use sim3x_avionics::suite::{DisplayPower, Reversion};

use super::*;

const LIVE_V: f64 = 28.0;

impl Flown {
    fn bus(&mut self, volts: f64) {
        self.electrics.avionics_bus = Some(Volts(volts));
    }

    /// Whether anybody follows a servo.
    fn is_flown(&self) -> bool {
        self.asked.follow.is_some()
    }
}

/// Level with the autopilot on, on a live bus.
fn engaged() -> Flown {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.bus(LIVE_V);
    flown.engage_level();
    flown.fly(1.0);
    assert!(flown.is_flown());
    flown
}

#[test]
fn a_dead_bus_takes_the_displays_and_the_servos_away() {
    let mut flown = engaged();
    flown.bus(0.0);
    flown.step();
    assert!(!flown.is_flown(), "the servos store nothing");
    assert!(flown.deck.suite.status.display.is_on(), "at once");
    flown.fly(1.0);
    let suite = &flown.deck.suite;
    assert_eq!(suite.status.display, DisplayPower::Off);
    assert!(!suite.afcs.is_engaged());
    assert!(!flown.is_flown());
    let tune = Command::Afcs(AfcsKey::Autopilot);
    assert!(!flown.deck.lets_through(&tune));
    // Time stands still for avionics without power.
    let dark = flown.deck.suite.clone();
    flown.fly(5.0);
    assert_eq!(flown.deck.suite, dark);
}

/// It shows no flight then, and has to lose its power all the same.
#[test]
fn a_display_in_its_configuration_mode_goes_dark_with_the_others() {
    let mut flown = engaged();
    flown.send(Command::Configure(ConfigurationCommand::Enter));
    let display = |flown: &Flown| flown.deck.suite.status.display;
    assert!(display(&flown).configuration().is_some());
    flown.bus(0.0);
    flown.fly(1.0);
    assert_eq!(display(&flown), DisplayPower::Off);
    flown.bus(LIVE_V);
    flown.fly(1.0);
    assert_eq!(display(&flown), DisplayPower::On, "for the flight");
}

#[test]
fn the_avionics_start_again_with_what_they_keep() {
    let mut flown = engaged();
    let tuned = RadioCommand::Active(TunerId::Com(0), 124_350);
    flown.send(Command::Radio(tuned));
    flown.send(Command::Select(Select::Baro(30.12)));
    flown.fly(1.0);
    flown.bus(0.0);
    flown.fly(3.0);
    flown.bus(LIVE_V);
    flown.step();
    assert!(flown.deck.has_started());
    let suite = &flown.deck.suite;
    assert!(suite.status.display.is_on());
    assert!(suite.sensed.uptime_s < 0.1);
    assert!(suite.sensed.aligning.is_some(), "it is found anew");
    assert_eq!(
        suite.status.attitude,
        Reversion::Standby,
        "it has a battery"
    );
    assert!(!suite.afcs.is_engaged(), "the crew engages it again");
    assert_eq!(suite.radios.com[0].active_khz, 124_350);
    assert_eq!(suite.selections.baro_inhg, STANDARD_INHG, "set anew");
    flown.step();
    assert!(!flown.deck.has_started());
    flown.fly(60.0);
    assert_eq!(flown.deck.suite.status.attitude, Reversion::Primary);
    flown.press(AfcsKey::Autopilot);
    flown.step();
    assert!(flown.is_flown());
}

#[test]
fn a_bus_that_changes_its_source_starts_nothing_again() {
    let mut flown = engaged();
    let on_for_s = flown.deck.suite.sensed.uptime_s;
    flown.bus(0.0);
    flown.fly(0.3);
    flown.bus(LIVE_V);
    flown.fly(0.5);
    let suite = &flown.deck.suite;
    assert!(suite.status.display.is_on());
    assert!(suite.sensed.uptime_s > on_for_s);
    assert_eq!(suite.status.attitude, Reversion::Primary);
}

#[test]
fn what_has_failed_stays_so_when_the_power_is_back() {
    let mut flown = engaged();
    let on_for_s = flown.deck.suite.sensed.uptime_s;
    flown.deck.failures.fail_at(Failure::Terrain, on_for_s);
    flown.fly(1.0);
    assert!(flown.deck.suite.sensed.terrain_failed);
    flown.bus(0.0);
    flown.fly(1.0);
    flown.bus(LIVE_V);
    flown.fly(1.0);
    assert!(flown.deck.suite.sensed.terrain_failed);
}

#[test]
fn the_meters_show_what_the_aeroplane_tells() {
    let mut flown = engaged();
    flown.electrics.main_bus = Some(Volts(24.6));
    flown.electrics.into_battery = Some(Amperes(-18.0));
    flown.step();
    let engine = &flown.deck.suite.sensed.engine;
    assert_eq!([engine.volts, engine.amps], [Some(24.6), Some(-18.0)]);
}

/// The keys whose lamps are lit.
fn lamps(flown: &Flown) -> Vec<AfcsKey> {
    flown.deck.mode_lamps().lit().collect()
}

#[test]
fn the_mode_controller_is_dark_on_a_dead_bus() {
    let mut flown = engaged();
    let lit = [
        AfcsKey::Autopilot,
        AfcsKey::Director,
        AfcsKey::Heading,
        AfcsKey::Altitude,
    ];
    assert_eq!(lamps(&flown), lit);
    flown.bus(0.0);
    flown.fly(1.0);
    for _ in 0..12 {
        flown.fly(0.1);
        assert_eq!(lamps(&flown), []);
    }
    flown.bus(LIVE_V);
    flown.fly(60.0);
    assert_eq!(lamps(&flown), [], "nothing is engaged yet");
    flown.press(AfcsKey::Autopilot);
    flown.step();
    assert_eq!(lamps(&flown), [AfcsKey::Autopilot, AfcsKey::Director]);
}

/// It has its own supply: a display that has failed takes the modes away, which live in it.
#[test]
fn without_the_display_no_mode_is_lit() {
    let mut flown = engaged();
    assert!(lamps(&flown).contains(&AfcsKey::Autopilot));
    flown
        .deck
        .failures
        .fail(Failure::Display(DisplayFailure::Power));
    flown.fly(1.0);
    assert_eq!(lamps(&flown), []);
}

/// 190-01134-12, "Power-Up": the audio panel tests itself as its power comes on, and then is as
/// it was left.
#[test]
fn the_audio_panel_is_dark_on_a_dead_bus_and_tests_itself_when_it_is_back() {
    let mut flown = engaged();
    flown.send(Command::Radio(RadioCommand::Audio(AudioSwitch::Speaker)));
    flown.step();
    let lit = |flown: &Flown| flown.deck.audio_lamps().lit().collect::<Vec<_>>();
    let left = lit(&flown);
    assert!(left.contains(&AudioLamp::Speaker) && left.len() < AUDIO_LAMPS.len());
    flown.bus(0.0);
    flown.fly(1.0);
    assert_eq!(lit(&flown), []);
    flown.bus(LIVE_V);
    flown.step();
    assert_eq!(lit(&flown), AUDIO_LAMPS);
    flown.fly(1.5);
    assert_eq!(lit(&flown), AUDIO_LAMPS);
    flown.fly(1.0);
    assert_eq!(lit(&flown), left);
}

/// A flight that begins in the air has had its avionics on for long.
#[test]
fn a_panel_that_has_been_on_for_long_does_not_test_itself() {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.step();
    assert!(flown.deck.suite.sensed.uptime_s > 60.0);
    assert!(flown.deck.audio_lamps().lit().count() < AUDIO_LAMPS.len());
}
