//! The communication radios: who is heard on them, and what they send.

use sim3x_avionics::command::{AudioSwitch, RadioCommand, TunerId};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::units::ComFault;
use sim3x_avionics::sensed::{GroundStation, Saying, Word};
use sim3x_avionics::suite::radios::{LinkCommand, TransponderMode};

use super::*;

impl Flown {
    fn radio(&mut self, command: RadioCommand) {
        self.send(Command::Radio(command));
    }

    /// Which radios receive and which send.
    fn on_the_air(&self) -> [[bool; 2]; 2] {
        let sensed = &self.deck.suite.sensed;
        [sensed.com_receiving, sensed.com_transmitting]
    }
}

const QUIET: [bool; 2] = [false; 2];

#[test]
fn a_radio_sends_while_its_key_is_held_and_hears_nothing_then() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.radio(RadioCommand::Active(TunerId::Com(0), 124_350));
    flown.step();
    assert_eq!(flown.on_the_air(), [QUIET; 2]);
    flown.cockpit.others_send = [true, false];
    flown.step();
    assert_eq!(flown.on_the_air(), [[true, false], QUIET]);
    flown.cockpit.push_to_talk = [true, false];
    flown.step();
    assert_eq!(flown.on_the_air(), [QUIET, [true, false]]);
    flown.radio(RadioCommand::Microphone(1));
    flown.step();
    assert_eq!(flown.on_the_air(), [[true, false], [false, true]]);
    // In a split the copilot has the second radio.
    flown.radio(RadioCommand::Audio(AudioSwitch::Split));
    flown.step();
    assert_eq!(flown.on_the_air(), [QUIET, [true, false]]);
    flown.cockpit.push_to_talk = [false, true];
    flown.step();
    assert_eq!(flown.on_the_air(), [[true, false], [false, true]]);
}

#[test]
fn a_key_held_too_long_has_got_stuck_and_no_longer_sends() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.cockpit.push_to_talk = [true, false];
    flown.fly(34.0);
    assert_eq!(flown.on_the_air()[1], [true, false]);
    flown.fly(2.0);
    let fault = |flown: &Flown| flown.deck.suite.sensed.units.com;
    assert_eq!(fault(&flown), [Some(ComFault::PilotKeyStuck), None]);
    assert_eq!(flown.on_the_air()[1], QUIET);
    flown.cockpit.push_to_talk = [true, true];
    flown.step();
    assert_eq!(flown.on_the_air()[1], [true, false], "the other key works");
    flown.fly(36.0);
    assert_eq!(fault(&flown), [Some(ComFault::BothKeysStuck), None]);
    flown.cockpit.push_to_talk = [false; 2];
    flown.step();
    assert_eq!(fault(&flown), [None; 2]);
}

#[test]
fn the_automatic_broadcast_of_an_airport_is_always_on_the_air() {
    let mut flown = Flown::at(FIELD, 70.0);
    let airport = flown.world.airport("KTST").unwrap();
    let mut automatic = airport.frequencies.iter();
    let atis = automatic.find(|f| f.service.contains("ATIS")).unwrap().khz;
    flown.radio(RadioCommand::Active(TunerId::Com(1), atis));
    flown.step();
    assert_eq!(flown.on_the_air(), [[false, true], QUIET]);
}

#[test]
fn radar_is_answered_every_few_seconds() {
    let mut flown = Flown::at(FIELD, 70.0);
    let (answered, steps) = answers(&mut flown);
    // Ten turns of every radar in reach.
    assert!((10..steps / 4).contains(&answered), "{answered} of {steps}");
}

#[test]
fn no_radar_is_answered_in_standby_or_far_from_all() {
    let mut flown = Flown::at(FIELD, 70.0);
    let standby = RadioCommand::Transponder(TransponderMode::Standby);
    flown.radio(standby);
    assert_eq!(answers(&mut flown).0, 0, "in standby");
    flown.radio(RadioCommand::Transponder(TransponderMode::On));
    assert!(answers(&mut flown).0 > 0, "switched on again");
    // Over the Atlantic, where nobody has a radar.
    let mut flown = Flown::at(LatLon::new(35.0, -50.0), 70.0);
    assert_eq!(answers(&mut flown).0, 0, "out at sea");
}

/// How often a radar is answered in 48 seconds of flight, and the steps in them.
fn answers(flown: &mut Flown) -> (usize, usize) {
    let (mut answered, mut steps) = (0, 0);
    flown.watch(48.0, |flown| {
        steps += 1;
        answered += usize::from(flown.deck.suite.sensed.units.replying);
    });
    (answered, steps)
}

#[test]
fn the_ground_stations_in_reach_are_told_with_their_signals() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.weather = true;
    flown.world = World::country();
    flown.fly(31.0);
    let link = &flown.deck.suite.sensed.data_link;
    assert!(link.uplink && !link.stations.is_empty());
    let near = |station: &GroundStation| station.at.distance_nm(FIELD) < 70.0;
    assert!(link.stations.iter().all(near), "{:?}", link.stations);
}

#[test]
fn an_airport_reads_out_the_weather_it_has() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.weather = true;
    flown.world = World::country();
    let airport = flown.world.airport("KTST").unwrap();
    let mut sent = airport.frequencies.iter();
    let atis = sent.find(|sent| sent.is_automatic()).unwrap().khz;
    flown.radio(RadioCommand::Active(TunerId::Com(0), atis));
    flown.radio(RadioCommand::Standby(TunerId::Com(1), atis));
    // The stations are looked up every half minute.
    flown.fly(31.0);
    let sensed = &flown.deck.suite.sensed;
    let [first, second] = sensed.broadcasts.clone();
    let begins = [
        Word::Letter('K'),
        Word::Letter('T'),
        Word::Letter('S'),
        Word::Letter('T'),
        Word::Saying(Saying::Airport),
        Word::Saying(Saying::Information),
    ];
    assert!(first.active.starts_with(&begins), "{:?}", first.active);
    assert!(first.active.contains(&Word::Saying(Saying::Altimeter)));
    assert_eq!(second.standby, first.active);
    assert!(second.active.is_empty());
    // It says the same until the next hour, and nothing to a radio that sends.
    flown.fly(5.0);
    let on_the_air = |flown: &Flown| flown.deck.suite.sensed.broadcasts[0].active.clone();
    assert_eq!(on_the_air(&flown), first.active);
    flown.cockpit.push_to_talk = [true, false];
    flown.step();
    assert!(on_the_air(&flown).is_empty());
    flown.cockpit.push_to_talk = [false; 2];
    // Another pilot is heard over it.
    flown.cockpit.others_send = [true, false];
    flown.step();
    assert!(on_the_air(&flown).is_empty());
    assert_eq!(flown.on_the_air(), [[true, false], QUIET]);
}

#[test]
fn the_dimmer_and_the_devices_in_the_cockpit_reach_the_display() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.step();
    assert_eq!(flown.deck.suite.sensed.light_bus, None);
    flown.cockpit.light_bus = Some(0.4);
    flown.cockpit.devices = vec!["Tablet".to_owned()];
    flown.radio(RadioCommand::Link(LinkCommand::Switch(true)));
    flown.step();
    let suite = &flown.deck.suite;
    assert_eq!(suite.sensed.light_bus, Some(0.4));
    assert_eq!(suite.radios.wireless.found, ["Tablet"]);
}
