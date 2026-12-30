//! What the modes hold, and how the wheel and the knob change it.

use super::table::{cruise, on_localizer, press, until_vertical};
use super::*;
use crate::aircraft::SpeedUnit;
use crate::demo::STEP_S;
use crate::refusal::{DirectorRefusal, Refusal};
use crate::sensed::Sensed;
use crate::suite::afcs::installation::AirspeedOnGround;
use crate::suite::afcs::{Afcs, Reference};

type Held = fn(&Flier) -> f64;

/// What the vertical mode keeps.
fn kept(flier: &Flier) -> f64 {
    flier.suite.afcs.reference().unwrap().number()
}

#[test]
fn a_click_of_the_wheel_is_a_step_of_the_mode() {
    let cases: [(AfcsKey, Held, f64); 3] = [
        (AfcsKey::Altitude, kept, 10.0),
        (AfcsKey::VerticalSpeed, kept, 100.0),
        // The nose up is slower.
        (AfcsKey::Airspeed, kept, -1.0),
    ];
    for (mode, held, step) in cases {
        let mut flier = cruise();
        press(&mut flier, &[AfcsKey::Autopilot, mode]);
        let begun = held(&flier);
        press(&mut flier, &[AfcsKey::Wheel(1)]);
        assert_eq!(held(&flier), begun + step, "p. 305, {mode:?} up");
        press(&mut flier, &[AfcsKey::Wheel(-3)]);
        assert_eq!(held(&flier), begun - 2.0 * step, "p. 305, {mode:?} down");
    }
    let mut flier = cruise();
    press(&mut flier, &[AfcsKey::Autopilot]);
    let begun = kept(&flier);
    press(&mut flier, &[AfcsKey::Wheel(3)]);
    assert_eq!(kept(&flier), begun + 1.5, "p. 305");
}

#[test]
fn the_wheel_moves_nothing_where_the_mode_holds_nothing() {
    let mut flier = on_localizer();
    let keys = [AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Approach];
    press(&mut flier, &keys);
    until_vertical(&mut flier, 300.0, Vertical::Glideslope);
    let before = flier.suite.afcs.clone();
    let refused = Err(Refusal::Director(DirectorRefusal::NothingToAdjust));
    assert_eq!(
        flier.ask(Command::Afcs(AfcsKey::Wheel(4))),
        refused,
        "p. 296"
    );
    assert_eq!(flier.suite.afcs, before);
    press(&mut flier, &[AfcsKey::Level]);
    assert_eq!(flier.ask(Command::Afcs(AfcsKey::Wheel(4))), refused);
}

#[test]
fn pitch_hold_begins_with_the_pitch_of_the_moment_within_its_limits() {
    for (pitch, held) in [(8.2, 8.0), (-6.0, -6.0), (27.0, 20.0), (-24.0, -15.0)] {
        let mut flier = cruise();
        flier.pitch_deg = pitch;
        flier.fly(STEP_S);
        press(&mut flier, &[AfcsKey::Director]);
        flier.fly(STEP_S);
        // The bars show it from there, no faster than the servos may move, whatever the hands
        // do meanwhile.
        flier.hands = Some([0.0, held + 3.0]);
        flier.tas_kt = 105.0;
        flier.fly(5.0);
        let bars = flier
            .suite
            .afcs
            .director()
            .and_then(|on| on.commands)
            .unwrap()
            .pitch_deg;
        assert!((bars - held).abs() < 0.6, "p. 307, {pitch} held {bars}");
    }
}

/// On the runway at `ground_kt`.
fn on_the_ground(ground_kt: f64) -> Flier {
    let mut flier = cruise();
    flier.fault = if ground_kt > 0.0 { rolls } else { stands };
    flier.fly(0.1);
    flier
}

fn stands(sensed: &mut Sensed) {
    ground(sensed, 0.0);
}

fn rolls(sensed: &mut Sensed) {
    ground(sensed, 40.0);
}

fn ground(sensed: &mut Sensed, kt: f64) {
    sensed.on_ground = true;
    if let Some(fix) = &mut sensed.gps {
        fix.ground_speed_kt = kt;
    }
    if let Some(air) = &mut sensed.air {
        air.ias_kt = kt;
    }
}

#[test]
fn airspeed_chosen_while_standing_is_the_one_to_climb_at() {
    let chosen = |flier: &mut Flier| {
        press(flier, &[AfcsKey::Airspeed]);
        flier.suite.afcs.reference().unwrap().number()
    };
    let ranges = cruise().suite.aircraft.autopilot.ranges;
    let AirspeedOnGround::Fixed(climb_kt) = ranges.airspeed_on_ground else {
        panic!("{ranges:?}");
    };
    assert_eq!(chosen(&mut on_the_ground(0.0)), climb_kt, "p. 311");
    let least_kt = ranges.airspeed_kt.least;
    assert_eq!(chosen(&mut on_the_ground(40.0)), least_kt, "rolling");
    let mut flying = cruise();
    let ias = flying.suite.sensed.air.unwrap().ias_kt;
    assert!((chosen(&mut flying) - ias).abs() <= 0.5);
}

#[test]
fn the_knob_to_the_right_takes_bank_off() {
    let cases = [
        (15.0, 3, Ok(()), 12.0),
        (-15.0, 3, Ok(()), -12.0),
        (15.0, -3, Ok(()), 18.0),
        (15.0, -9, Ok(()), 20.0),
        (-15.0, -9, Ok(()), -20.0),
        (15.0, 10, Ok(()), 0.0),
        (-8.0, 3, Ok(()), 0.0),
        (-8.0, 30, Ok(()), 0.0),
        (
            3.0,
            -2,
            Err(Refusal::Director(DirectorRefusal::NothingToAdjust)),
            0.0,
        ),
    ];
    for (bank, clicks, answer, held) in cases {
        let mut flier = cruise();
        flier.roll_deg = bank;
        // The wings do not move between the step and the key.
        flier.hands = Some([bank, flier.pitch_deg]);
        flier.fly(STEP_S);
        press(&mut flier, &[AfcsKey::Director]);
        assert_eq!(flier.ask(Command::Afcs(AfcsKey::Bank(clicks))), answer);
        let now = flier.suite.afcs.director().unwrap().kept_bank_deg.unwrap();
        assert_eq!(now, held, "p. 319, {clicks} clicks at {bank}");
    }
}

#[test]
fn a_descent_is_rejoined_at_no_more_than_500_feet_a_minute_beside_its_own() {
    let mut flier = table::descent(1_500.0);
    until_vertical(&mut flier, 1_200.0, Vertical::Descent);
    flier.thrust -= 0.8;
    flier.fly(30.0);
    // A lower setting puts the aircraft five hundred feet above the path.
    flier.send(Command::Select(Select::Baro(30.42)));
    // The aircraft swings a little past the rate before it settles on it.
    flier.fly(9.0);
    for _ in 0..16 {
        flier.fly(0.5);
        let path = flier.suite.vnav.path.unwrap();
        assert!(path.above_ft.unwrap() > 150.0, "still far above the path");
        let steeper = path.path_fpm - flier.vs_fpm;
        assert!((400.0..=500.0).contains(&steeper), "p. 313, {steeper}");
    }
}

/// Pages 309 and 310: the altitude of the moment to the nearest ten feet, and its vertical
/// speed to the nearest hundred feet a minute.
#[test]
fn altitude_and_vertical_speed_of_the_moment_are_held_to_the_nearest_round_figure() {
    let mut flier = cruise();
    for (altitude_ft, held_ft) in [(3_014.0, 3_010.0), (3_016.0, 3_020.0), (2_996.0, 3_000.0)] {
        flier.altitude_ft = altitude_ft;
        flier.fly(STEP_S);
        press(&mut flier, &[AfcsKey::Altitude]);
        assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Altitude));
        assert_eq!(
            flier.suite.afcs.reference().unwrap().number(),
            held_ft,
            "{altitude_ft}"
        );
        press(&mut flier, &[AfcsKey::Altitude]);
    }
    type Fault = fn(&mut Sensed);
    let cases: [(Fault, f64); 4] = [
        (|sensed| climbing(sensed, 440.0), 400.0),
        (|sensed| climbing(sensed, 460.0), 500.0),
        (|sensed| climbing(sensed, -340.0), -300.0),
        (|sensed| climbing(sensed, -360.0), -400.0),
    ];
    for (fault, held_fpm) in cases {
        flier.fault = fault;
        // The avionics smooth what the air data tell.
        flier.fly(20.0);
        press(&mut flier, &[AfcsKey::VerticalSpeed]);
        assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::VerticalSpeed));
        assert_eq!(
            flier.suite.afcs.reference(),
            Some(Reference::VerticalSpeed(held_fpm))
        );
        press(&mut flier, &[AfcsKey::VerticalSpeed]);
    }
}

fn climbing(sensed: &mut Sensed, fpm: f64) {
    if let Some(air) = &mut sensed.air {
        air.vs_fpm = fpm;
    }
}

#[test]
fn a_speed_to_hold_is_a_whole_number_of_what_it_is_read_in() {
    use SpeedUnit::{KilometresPerHour, Knots, MilesPerHour};
    for unit in [Knots, MilesPerHour, KilometresPerHour] {
        let mut flier = Flier::at(270.0, 40.0, 90.0);
        flier.suite.aircraft.speed_unit = unit;
        flier.suite.afcs = Afcs::tested(&flier.suite.aircraft);
        press(&mut flier, &[AfcsKey::Airspeed]);
        let read = |flier: &Flier| unit.of_kt(kept(flier));
        let begun = read(&flier);
        let flown = unit.of_kt(flier.suite.sensed.air.unwrap().ias_kt);
        assert!(
            (begun - libm::round(flown)).abs() < 1e-9,
            "{unit:?} {begun}"
        );
        press(&mut flier, &[AfcsKey::Wheel(3)]);
        assert!((read(&flier) - (begun - 3.0)).abs() < 1e-9, "{unit:?}");
    }
}
