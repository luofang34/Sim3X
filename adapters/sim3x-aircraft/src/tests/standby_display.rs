//! The standby display as a unit of the aircraft: what it shows is what the display hears of it, and
//! it goes on where the display does not.

use avionics_base::readings::Volts;
use sim3x_avionics::sensed::failures::{Failure, StandbyFailure};
use sim3x_avionics::suite::DisplayPower;
use sim3x_stack::aircraft::n642sp;
use sim3x_stack::{Fitting, Kept};
use sim3x_standby::{Horizon, View};

use super::*;

const LIVE: Option<Volts> = Some(Volts(28.0));
const DEAD: Option<Volts> = Some(Volts(0.0));

/// The aeroplane in flight on a live bus, with a standby display and no other unit.
fn fitted() -> Flown {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.electrics.avionics_bus = LIVE;
    let fitting = Fitting {
        standby: n642sp().standby,
        ..Fitting::default()
    };
    flown.deck.fit_units(&fitting, &Kept::default()).unwrap();
    flown.fly(1.0);
    flown
}

fn seen(flown: &Flown) -> Option<View> {
    flown.deck.stack().standby().unwrap().view()
}

fn turn(flown: &mut Flown, clicks: i32) {
    flown.deck.stack_mut().standby_mut().unwrap().turn(clicks);
}

/// The knob is pressed for a moment.
fn push(flown: &mut Flown) {
    for is_held in [true, false] {
        flown.cockpit.standby_knob_is_held = is_held;
        flown.fly(0.1);
    }
}

/// Its battery carries it (190-01112-12 sec. 1): the crew flies by it when all else is dark.
#[test]
fn it_goes_on_when_the_bus_is_dead() {
    let mut flown = fitted();
    flown.electrics.avionics_bus = DEAD;
    flown.fly(5.0);
    assert_ne!(flown.deck.suite.status.display, DisplayPower::On);
    let attitude = |flown: &Flown| seen(flown).unwrap().horizon.attitude().unwrap();
    let before = attitude(&flown);
    flown.hands.pitch += 0.2;
    flown.fly(2.0);
    let after = attitude(&flown);
    assert!((after.pitch_deg - before.pitch_deg).abs() > 0.5, "it lives");

    let air = seen(&flown).unwrap().air.unwrap();
    assert!(
        (air.altitude_ft - flown.height_ft()).abs() < 100.0,
        "{air:?}"
    );
    turn(&mut flown, 5);
    flown.fly(1.0);
    let higher = seen(&flown).unwrap().air.unwrap().altitude_ft;
    assert!(flown.deck.stack().standby().unwrap().setting_inhg() > 29.96);
    assert!(higher > flown.height_ft(), "its knob works: {higher}");
    assert!(seen(&flown).unwrap().battery.is_some());
}

/// What the display is told of it is what stands on it.
#[test]
fn the_display_hears_what_it_shows() {
    let flown = fitted();
    let heard = flown.deck.suite.sensed.standby.unwrap();
    let shown = seen(&flown).unwrap();
    let (says, shows) = (heard.attitude.unwrap(), shown.horizon.attitude().unwrap());
    assert_eq!(says.pitch_deg, shows.pitch_deg);
    assert_eq!(says.roll_deg, shows.roll_deg);
    assert_eq!(says.heading_deg, shown.heading.map(|it| it.deg));
    assert_eq!(heard.air.unwrap().ias_kt, shown.air.unwrap().ias_kt);
    assert!(flown.deck.suite.status.uncompared.is_empty());
}

/// There is one setting of its altimeter, whichever knob is turned.
#[test]
fn its_knob_and_that_of_the_display_set_both_altimeters() {
    let mut flown = fitted();
    let settings = |flown: &Flown| {
        let own = flown.deck.stack().standby().unwrap().setting_inhg();
        [flown.deck.suite.selections.baro_inhg, own]
    };
    flown.send(Command::Select(Select::Baro(30.11)));
    flown.fly(0.5);
    assert_eq!(settings(&flown), [30.11, 30.11]);
    turn(&mut flown, -3);
    flown.fly(0.5);
    assert_eq!(settings(&flown), [30.08, 30.08]);
    flown.deck.set_standby_baro(29.74);
    flown.fly(0.5);
    assert_eq!(settings(&flown), [29.74, 29.74]);
}

/// There is one selected heading and one selected altitude too (190-02472-02 Rev. 10, sec. 8.17).
#[test]
fn its_menu_and_the_knobs_of_the_display_select_for_both() {
    let mut flown = fitted();
    let selected = |flown: &Flown| {
        let own = flown.deck.stack().standby().unwrap();
        let ours = &flown.deck.suite.selections;
        [
            (Some(ours.heading_deg), ours.altitude_ft),
            (
                own.selected_heading().map(f64::from),
                own.selected_altitude().map(f64::from),
            ),
        ]
    };
    assert_eq!(selected(&flown), [(Some(360.0), None); 2]);
    flown.send(Command::Select(Select::Heading(123.0)));
    flown.send(Command::Select(Select::Altitude(5_500.0)));
    flown.fly(0.5);
    assert_eq!(selected(&flown), [(Some(123.0), Some(5_500.0)); 2]);
    // The menu, to the box of the heading and then to that of the altitude.
    for (to_box, clicks) in [(1, -4), (2, 7)] {
        push(&mut flown);
        turn(&mut flown, to_box);
        push(&mut flown);
        turn(&mut flown, clicks);
        push(&mut flown);
    }
    flown.fly(0.5);
    assert_eq!(selected(&flown), [(Some(119.0), Some(6_200.0)); 2]);
}

/// The display that has been dark takes the altitude from the one that has not.
#[test]
fn what_is_selected_outlasts_the_dark_of_one_of_them() {
    let mut flown = fitted();
    flown.send(Command::Select(Select::Altitude(5_500.0)));
    flown.fly(0.5);
    flown.electrics.avionics_bus = DEAD;
    flown.fly(5.0);
    push(&mut flown);
    turn(&mut flown, 2);
    push(&mut flown);
    turn(&mut flown, -10);
    push(&mut flown);
    flown.electrics.avionics_bus = LIVE;
    flown.fly(2.0);
    assert_eq!(flown.deck.suite.selections.altitude_ft, Some(4_500.0));
}

/// A unit that is out is one that the display does not hear, and its alert says so.
#[test]
fn the_display_misses_one_that_its_key_has_put_out() {
    let mut flown = fitted();
    flown.cockpit.standby_power_is_held = true;
    flown.fly(6.0);
    flown.cockpit.standby_power_is_held = false;
    flown.fly(2.0);
    assert_eq!(seen(&flown), None);
    assert_eq!(flown.deck.suite.sensed.standby, None);
    let uncompared = &flown.deck.suite.status.uncompared;
    assert!(uncompared.iter().any(|it| *it == "ATT"), "{uncompared:?}");
}

/// One failure crosses out what it takes, on the unit and in what the display hears.
#[test]
fn what_has_failed_of_it_is_missing_on_both() {
    for (failure, has_attitude, has_air) in [
        (StandbyFailure::Attitude, false, true),
        (StandbyFailure::AirData, true, false),
    ] {
        let mut flown = fitted();
        flown.deck.failures.fail(Failure::Standby(failure));
        flown.fly(1.0);
        let (shown, heard) = (seen(&flown).unwrap(), flown.deck.suite.sensed.standby);
        assert_eq!(shown.horizon == Horizon::Failed, !has_attitude);
        assert_eq!(shown.air.is_some(), has_air);
        let heard = heard.unwrap();
        assert_eq!(heard.attitude.is_some(), has_attitude);
        assert_eq!(heard.air.is_some(), has_air);
    }
    let mut flown = fitted();
    let lost = Failure::Standby(StandbyFailure::Lost);
    flown.deck.failures.fail(lost);
    flown.fly(1.0);
    assert_eq!(seen(&flown), None);
    assert_eq!(flown.deck.suite.sensed.standby, None);
}

/// Whoever fits it into an aircraft whose bus is dead has it dark, and it aligns when the bus
/// comes.
#[test]
fn it_aligns_with_the_avionics_after_a_cold_start() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.electrics.avionics_bus = DEAD;
    flown.fly(1.0);
    flown.deck.fit_units(&n642sp(), &Kept::default()).unwrap();
    flown.fly(1.0);
    assert_eq!(seen(&flown), None);
    flown.electrics.avionics_bus = LIVE;
    flown.fly(2.0);
    assert_eq!(seen(&flown).unwrap().horizon, Horizon::Levelling);
    assert!(seen(&flown).unwrap().air.is_some());
    let heard = flown.deck.suite.sensed.standby.unwrap();
    assert!(heard.attitude.is_none() && heard.air.is_some());
}

/// It dims by the sky that is drawn when all else is dark as well.
#[test]
fn it_dims_by_the_drawn_sky_on_its_battery() {
    let mut flown = fitted();
    flown.electrics.avionics_bus = DEAD;
    flown.fly(5.0);
    let light = |flown: &Flown| flown.deck.stack().standby().unwrap().light().unwrap();
    let by_day = light(&flown);
    flown.chosen_sky_s = Some(START_UNIX_S + 43_200.0);
    flown.fly(1.0);
    assert!(light(&flown) < 0.5 * by_day);
}

/// Its setting and the charge of its battery stay for the next flight.
#[test]
fn it_keeps_its_setting_and_its_charge() {
    let mut flown = fitted();
    turn(&mut flown, 7);
    flown.electrics.avionics_bus = DEAD;
    flown.fly(60.0);
    let kept = flown.deck.stack().kept();
    let memory = kept.standby.unwrap();
    assert!(memory.charge < 1.0);
    flown.deck.fit_units(&n642sp(), &kept).unwrap();
    let own = flown.deck.stack().standby().unwrap();
    assert_eq!(own.memory(), memory);
    assert!((own.setting_inhg() - 29.99).abs() < 1e-9);
}

/// An aircraft without it has the standby instrument as before, on or off with the bus alike.
#[test]
fn without_the_unit_the_instrument_goes_on_measuring_on_a_dead_bus() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.electrics.avionics_bus = DEAD;
    flown.fly(20.0);
    flown.electrics.avionics_bus = LIVE;
    flown.step();
    let heard = flown.deck.suite.sensed.standby.unwrap();
    assert!(heard.attitude.is_some());
    // An instrument that began to measure now would not know it yet.
    assert!(heard.air.unwrap().vs_fpm.abs() > 0.0);
}
