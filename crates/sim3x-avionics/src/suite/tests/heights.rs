//! What the crew is told of the heights: the minimums, and the altitude that is selected.

use super::*;
use crate::command::Setting;
use crate::suite::afcs::{AfcsKey, Vertical};
use crate::suite::alerts::AltitudeAlerter;
use crate::suite::selections::Selections;
use alloc::string::ToString;

#[test]
fn minimums_are_reached_and_called_anew_after_a_climb() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    flier.send(Command::Select(Select::Minimums(Some(2_000.0))));
    let stage = |flier: &mut Flier, altitude: f64, vs_fpm: f64| {
        flier.altitude_ft = altitude;
        flier.vs_fpm = vs_fpm;
        flier.fly(STEP_S);
        (
            flier.suite.alerts.minimums,
            heard(&flier.suite, Sound::Minimums),
        )
    };
    let flown = [
        (2_200.0, -500.0, MinimumsStage::Away, 0),
        (2_090.0, -500.0, MinimumsStage::Away, 0),
        (1_995.0, -500.0, MinimumsStage::Reached, 1),
        (2_040.0, 500.0, MinimumsStage::Reached, 1),
        (2_060.0, 500.0, MinimumsStage::Away, 1),
        // Down again without having climbed away: seen, and not called.
        (1_990.0, -500.0, MinimumsStage::Reached, 1),
        (2_060.0, 500.0, MinimumsStage::Away, 1),
        (2_160.0, 500.0, MinimumsStage::Away, 1),
        (2_090.0, 500.0, MinimumsStage::Away, 1),
        (1_990.0, -500.0, MinimumsStage::Reached, 2),
    ];
    for (altitude, vs, wanted, calls) in flown {
        assert_eq!(
            stage(&mut flier, altitude, vs),
            (wanted, calls),
            "{altitude}"
        );
    }
}

/// The unit detects the descent to them (190-02472-00, "Barometric Minimum Alert"): what lies above
/// the aircraft already is not descended to, whether it was just set or the air data is just back.
#[test]
fn minimums_above_the_aircraft_are_called_only_after_a_climb_over_them() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    let at = |flier: &mut Flier, altitude: f64| {
        flier.altitude_ft = altitude;
        flier.vs_fpm = -500.0;
        flier.fly(STEP_S);
        (
            flier.suite.alerts.minimums == MinimumsStage::Reached,
            heard(&flier.suite, Sound::Minimums),
        )
    };
    let select = |flier: &mut Flier, ft: f64| {
        flier.send(Command::Select(Select::Minimums(Some(ft))));
    };
    assert_eq!(at(&mut flier, 1_500.0), (false, 0));
    select(&mut flier, 2_000.0);
    for altitude in [1_490.0, 1_400.0] {
        assert_eq!(at(&mut flier, altitude), (false, 0), "{altitude}");
    }
    // Others that lie below it are descended to, and higher ones are not.
    select(&mut flier, 1_300.0);
    assert_eq!(at(&mut flier, 1_350.0), (false, 0));
    assert_eq!(at(&mut flier, 1_290.0), (true, 1));
    select(&mut flier, 1_800.0);
    assert_eq!(at(&mut flier, 1_280.0), (false, 1));
    assert_eq!(at(&mut flier, 1_900.0), (false, 1));
    // Nobody has seen the way down while there was no altitude.
    flier.fault = |sensed| sensed.air = None;
    assert_eq!(at(&mut flier, 1_850.0), (false, 1));
    flier.fault = |_| {};
    assert_eq!(at(&mut flier, 1_750.0), (false, 1));
    assert_eq!(at(&mut flier, 1_900.0), (false, 1));
    assert_eq!(at(&mut flier, 1_790.0), (true, 2));
    // What was reached is so still, and is not called twice.
    flier.fault = |sensed| sensed.air = None;
    at(&mut flier, 1_780.0);
    flier.fault = |_| {};
    assert_eq!(at(&mut flier, 1_770.0), (true, 2));
}

#[test]
fn the_minimums_are_not_called_with_their_switch_off() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    let reach = |flier: &mut Flier| {
        for (altitude, vs_fpm) in [(2_300.0, 500.0), (2_050.0, -500.0), (1_990.0, -500.0)] {
            flier.altitude_ft = altitude;
            flier.vs_fpm = vs_fpm;
            flier.fly(STEP_S);
        }
        assert_eq!(flier.suite.alerts.minimums, MinimumsStage::Reached);
        heard(&flier.suite, Sound::Minimums)
    };
    flier.send(Command::Select(Select::Minimums(Some(2_000.0))));
    assert_eq!(reach(&mut flier), 1);
    let mut sound = flier.suite.settings.sound;
    sound.minimums = false;
    flier.send(Command::Set(Setting::Sound(sound)));
    assert_eq!(reach(&mut flier), 1);
}

#[test]
fn the_selected_altitude_flashes_five_seconds_at_each_event_and_begins_anew_when_changed() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    let mut at = |altitude: f64, selected: Option<f64>| {
        if let Some(ft) = selected {
            flier.send(Command::Select(Select::Altitude(ft)));
        }
        flier.altitude_ft = altitude;
        flier.vs_fpm = 0.0;
        flier.fly(STEP_S);
        let flashes = |flier: &Flier| flier.suite.alerts.altitude.flashes();
        let begins = flashes(&flier);
        flier.fly(4.8);
        let still = flashes(&flier);
        flier.fly(0.4);
        (
            begins && still && !flashes(&flier),
            flier.suite.alerts.altitude.deviated(),
            heard(&flier.suite, Sound::Altitude),
        )
    };
    let no_event = |tones| (false, false, tones);
    let flown = [
        (5_000.0, None, no_event(0), "nothing is selected"),
        (5_000.0, Some(8_000.0), no_event(0), "far away"),
        (6_980.0, None, no_event(0), "more than a thousand feet"),
        (7_020.0, None, (true, false, 1), "within a thousand feet"),
        (7_780.0, None, no_event(1), "more than two hundred feet"),
        (7_820.0, None, (true, false, 2), "within two hundred feet"),
        (8_000.0, None, no_event(2), "reached"),
        (8_180.0, None, no_event(2), "still within two hundred feet"),
        (8_220.0, None, (true, true, 3), "left"),
        (8_100.0, None, (true, false, 4), "back in the band"),
        // Another altitude: the alerter begins anew where the aircraft now is.
        (8_100.0, Some(9_500.0), no_event(4), "another is selected"),
        (
            8_600.0,
            None,
            (true, false, 5),
            "within a thousand feet of it",
        ),
        (
            9_400.0,
            None,
            (true, false, 6),
            "within two hundred feet of it",
        ),
    ];
    for (altitude, selected, wanted, what) in flown {
        assert_eq!(at(altitude, selected), wanted, "{what}");
    }
}

/// What is passed is told each time (190-02472-00, "Altitude Alerting"), also where the aircraft
/// turned back before it had levelled off.
#[test]
fn a_band_that_was_left_again_is_announced_again() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    flier.send(Command::Select(Select::Altitude(8_000.0)));
    let mut at = |altitude: f64| {
        flier.altitude_ft = altitude;
        flier.vs_fpm = 0.0;
        flier.fly(STEP_S);
        let alerter = &flier.suite.alerts.altitude;
        let shows = (alerter.flashes(), alerter.deviated());
        flier.fly(6.0);
        (shows, heard(&flier.suite, Sound::Altitude))
    };
    let quiet = (false, false);
    let flown = [
        (5_000.0, (quiet, 0)),
        (7_100.0, ((true, false), 1)),
        (6_900.0, (quiet, 1)),
        (7_100.0, ((true, false), 2)),
        // Within two hundred feet, and out again.
        (7_850.0, ((true, false), 3)),
        (7_750.0, ((true, true), 4)),
        (7_850.0, ((true, false), 5)),
    ];
    for (altitude, wanted) in flown {
        assert_eq!(at(altitude), wanted, "{altitude}");
    }
}

/// A display that is sent the state goes on as the one that sent it, wherever the aircraft was.
#[test]
fn the_altitude_alerter_crosses_a_wire_at_every_stage() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    let mut seen = 0;
    let mut cross = |flier: &mut Flier, case: &str| {
        for _ in 0..60 {
            let bytes = postcard::to_allocvec(&flier.suite.alerts.altitude).unwrap();
            let copy: AltitudeAlerter = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(copy, flier.suite.alerts.altitude, "{case}");
            seen += usize::from(copy.flashes());
            flier.fly(0.1);
        }
    };
    cross(&mut flier, "none is selected");
    flier.send(Command::Select(Select::Altitude(8_000.0)));
    // Far, coming near, there, away again and back; and there and gone from the start.
    for altitude in [5_000.0, 7_100.0, 7_900.0, 7_600.0, 8_000.0] {
        flier.altitude_ft = altitude;
        cross(&mut flier, &altitude.to_string());
    }
    flier.send(Command::Select(Select::Altitude(8_100.0)));
    cross(&mut flier, "another where the aircraft is");
    flier.altitude_ft = 8_900.0;
    cross(&mut flier, "and it leaves");
    flier.fault = |sensed| sensed.air = None;
    cross(&mut flier, "no altitude");
    assert!(seen > 200, "it flashed in {seen} of the copies");
}

/// Whenever the altitude is changed, the alerter is reset (190-02472-00, "Altitude Alerting").
#[test]
fn an_altitude_just_selected_does_not_flash_for_the_one_before() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    flier.altitude_ft = 5_000.0;
    flier.send(Command::Select(Select::Altitude(8_000.0)));
    flier.fly(STEP_S);
    flier.altitude_ft = 7_100.0;
    flier.fly(STEP_S);
    assert!(flier.suite.alerts.altitude.flashes());
    flier.send(Command::Select(Select::Altitude(9_000.0)));
    flier.fly(STEP_S);
    assert!(!flier.suite.alerts.altitude.flashes());
    assert_eq!(heard(&flier.suite, Sound::Altitude), 1);
}

#[test]
fn the_altitude_alerter_is_silent_with_its_switch_off_and_still_flashes() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    let mut sound = flier.suite.settings.sound;
    sound.altitude = false;
    flier.send(Command::Set(Setting::Sound(sound)));
    flier.altitude_ft = 5_000.0;
    flier.send(Command::Select(Select::Altitude(8_000.0)));
    flier.fly(STEP_S);
    flier.altitude_ft = 7_100.0;
    flier.fly(STEP_S);
    assert!(flier.suite.alerts.altitude.flashes());
    assert_eq!(heard(&flier.suite, Sound::Altitude), 0);
}

#[test]
fn no_altitude_is_selected_until_the_knob_is_turned() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    flier.altitude_ft = 3_240.0;
    flier.fly(1.0);
    flier.suite.selections = Selections::default();
    for key in [AfcsKey::Autopilot, AfcsKey::VerticalSpeed] {
        flier.send(Command::Afcs(key));
    }
    flier.fly(1.0);
    assert_eq!(flier.suite.selections.altitude_ft, None);
    assert_eq!(flier.suite.afcs.vertical_armed().altitude, None);
    // The first turn begins where the aircraft is.
    let now = flier.suite.flight.altitude_ft.unwrap();
    flier.send(Command::Select(Select::TurnAltitude(5)));
    let selected = flier.suite.selections.altitude_ft.unwrap();
    assert!((400.0..=500.0).contains(&(selected - now)), "{selected}");
    assert!((selected % 100.0).abs() < 1e-9);
    flier.fly(0.2);
    let armed = flier.suite.afcs.vertical_armed().altitude;
    assert_eq!(armed, Some(Vertical::SelectedCapture));
}
