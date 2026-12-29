//! The slowest and the fastest speed the autopilot flies at.

use crate::command::{Command, Select};
use crate::demo::Flier;
use crate::sensed::failures::{AutopilotFailure, Failure};
use crate::suite::afcs::installation::{SlowEnd, SlowSign};
use crate::suite::afcs::{AfcsKey, Reference, SpeedLimit, Vertical};
use crate::suite::alerts::Sound;

use super::{heard, press};

fn ias_kt(flier: &Flier) -> f64 {
    flier.suite.sensed.air.unwrap().ias_kt
}

/// The slowest speed, and the one from which it is no longer slow.
fn slow_kt(flier: &Flier) -> [f64; 2] {
    let slow = flier.suite.aircraft.autopilot.speeds.slow.unwrap();
    match (slow.rule.begins, slow.rule.ends) {
        (SlowSign::Airspeed(from), SlowEnd::Airspeed(until)) => [from, until],
        other => panic!("{other:?}"),
    }
}

/// The fastest speed, and the one from which it is no longer fast.
fn fast_kt(flier: &Flier) -> [f64; 2] {
    let fast = flier.suite.aircraft.autopilot.speeds.fast;
    [fast.from_kt, fast.until_kt]
}

fn is_at(flier: &Flier, limit: SpeedLimit) -> bool {
    flier.suite.afcs.shown().speed.beyond == Some(limit)
}

/// Holds an altitude without the power for it.
fn slowing() -> Flier {
    let mut flier = Flier::at(270.0, 40.0, 90.0);
    press(&mut flier, AfcsKey::Autopilot);
    press(&mut flier, AfcsKey::Altitude);
    flier.thrust = 0.2;
    flier
}

/// Dives with more power than the speed allows.
fn diving() -> Flier {
    let mut flier = Flier::at(270.0, 40.0, 90.0);
    flier.altitude_ft = 9_000.0;
    flier.send(Command::Select(Select::Altitude(1_000.0)));
    press(&mut flier, AfcsKey::Autopilot);
    press(&mut flier, AfcsKey::VerticalSpeed);
    press(&mut flier, AfcsKey::Wheel(-20));
    flier.thrust += 1.6;
    flier
}

/// Its voice belongs to the controller (190-02291-02, "Messages and Annunciations").
#[test]
fn a_limit_is_not_called_by_a_controller_without_voices() {
    let mut flier = slowing();
    let missing = Failure::Autopilot(AutopilotFailure::VoicesMissing);
    flier.failures.fail(missing);
    assert!(flier.fly_until(120.0, |f| is_at(f, SpeedLimit::Slowest)));
    assert!(!heard(&flier, Sound::Airspeed));
    assert!(flier.suite.standing().all(|sound| sound != Sound::Airspeed));
}

/// The altitude is held down to the slowest speed. From there the nose is lowered until the
/// aircraft is quicker again than it needs to be, and only then is the altitude regained.
#[test]
fn a_slow_autopilot_lowers_the_nose_until_it_is_quick_again() {
    let mut flier = slowing();
    let [slowest, quick_again] = slow_kt(&flier);
    let begun_ft = flier.altitude_ft;
    assert!(flier.fly_until(120.0, |f| is_at(f, SpeedLimit::Slowest)));
    assert!((ias_kt(&flier) - slowest).abs() < 0.5, "{}", ias_kt(&flier));
    assert!((flier.altitude_ft - begun_ft).abs() < 100.0);
    assert!(heard(&flier, Sound::Airspeed));
    let mut least = f64::INFINITY;
    for _ in 0..300 {
        flier.fly(1.0);
        least = least.min(ias_kt(&flier));
        assert!(is_at(&flier, SpeedLimit::Slowest));
    }
    assert!(least > slowest - 3.0, "{least}");
    // Without power it cannot be quicker, only as quick.
    assert!(
        (ias_kt(&flier) - quick_again).abs() < 1.0,
        "{}",
        ias_kt(&flier)
    );
    assert!(flier.vs_fpm < -300.0);
    flier.thrust = 1.6;
    assert!(flier.fly_until(60.0, |f| f.suite.afcs.shown().speed.beyond.is_none()));
    assert!(ias_kt(&flier) > quick_again);
    assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Altitude));
    flier.fly(5.0);
    assert!(flier.vs_fpm > 0.0, "{}", flier.vs_fpm);
}

/// Down it goes without power too (190-02291-02, "Underspeed Protection": it ends as soon as the
/// speed is exceeded that the nose is lowered for).
#[test]
fn a_descent_ends_the_limit_of_the_slowest_speed_without_power() {
    let mut flier = slowing();
    assert!(flier.fly_until(120.0, |f| is_at(f, SpeedLimit::Slowest)));
    flier.fly(60.0);
    assert!(is_at(&flier, SpeedLimit::Slowest));
    flier.send(Command::Select(Select::Altitude(0.0)));
    press(&mut flier, AfcsKey::VerticalSpeed);
    press(&mut flier, AfcsKey::Wheel(-10));
    assert!(flier.fly_until(60.0, |f| f.suite.afcs.shown().speed.beyond.is_none()));
    let [_, quick_again] = slow_kt(&flier);
    assert!(ias_kt(&flier) < quick_again + 1.5, "{}", ias_kt(&flier));
}

#[test]
fn a_fast_autopilot_raises_the_nose_until_it_is_slow_again() {
    let mut flier = diving();
    let [fastest, slow_again] = fast_kt(&flier);
    assert!(flier.fly_until(120.0, |f| is_at(f, SpeedLimit::Fastest)));
    assert!((ias_kt(&flier) - fastest).abs() < 0.5, "{}", ias_kt(&flier));
    assert!(heard(&flier, Sound::Airspeed));
    let dived = flier.pitch_deg;
    let mut most = 0.0_f64;
    for _ in 0..30 {
        flier.fly(1.0);
        most = most.max(ias_kt(&flier));
    }
    assert!(ias_kt(&flier) < slow_again + 1.0, "{}", ias_kt(&flier));
    assert!(most < fastest + 4.0, "{most}");
    assert!(flier.pitch_deg > dived + 1.0, "{} {dived}", flier.pitch_deg);
    assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::VerticalSpeed));
    flier.thrust = 0.0;
    assert!(flier.fly_until(60.0, |f| f.suite.afcs.shown().speed.beyond.is_none()));
    assert!(ias_kt(&flier) < slow_again);
}

/// The wheel asks for no speed the autopilot would fly away from.
#[test]
fn the_wheel_goes_from_60_knots_to_10_below_the_greatest() {
    let mut flier = Flier::at(270.0, 40.0, 90.0);
    press(&mut flier, AfcsKey::Autopilot);
    press(&mut flier, AfcsKey::Airspeed);
    let never_exceed = flier.suite.aircraft.speeds.never_exceed_kt;
    for (clicks, ends_at) in [(200, 60.0), (-200, never_exceed - 10.0)] {
        press(&mut flier, AfcsKey::Wheel(clicks));
        assert_eq!(
            flier.suite.afcs.reference(),
            Some(Reference::Airspeed(ends_at))
        );
    }
    let ([_, quick_again], [_, slow_again]) = (slow_kt(&flier), fast_kt(&flier));
    assert_eq!([quick_again, slow_again], [65.0, never_exceed - 15.0]);
}

/// The voice speaks as a limit is come to, not for as long as it is held.
#[test]
fn a_limit_of_the_speed_is_spoken_once() {
    let mut flier = slowing();
    let spoken = |flier: &Flier| {
        let sounds = flier.suite.alerts.sounds.iter();
        let airspeed = sounds.filter(|(_, sound)| *sound == Sound::Airspeed);
        airspeed.count()
    };
    assert!(flier.fly_until(120.0, |f| is_at(f, SpeedLimit::Slowest)));
    assert_eq!(spoken(&flier), 1);
    flier.fly(30.0);
    assert!(is_at(&flier, SpeedLimit::Slowest));
    assert_eq!(spoken(&flier), 1);
}

/// Without the autopilot the bars go on showing what the mode wants. What protects a pilot
/// who flies by hand are the servos themselves.
#[test]
fn a_pilot_by_hand_has_no_limit_of_the_autopilot() {
    let mut flier = slowing();
    assert!(flier.fly_until(120.0, |f| is_at(f, SpeedLimit::Slowest)));
    press(&mut flier, AfcsKey::Disconnect);
    flier.fly(0.1);
    assert!(
        flier.suite.afcs.director().is_some() && flier.suite.afcs.shown().speed.beyond.is_none()
    );
}
