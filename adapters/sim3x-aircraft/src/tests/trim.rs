//! What moves the pitch trim of the aeroplane, and what does not.

use sim3x_avionics::sensed::failures::Failure;
use sim3x_avionics::suite::afcs::Disconnect;

use super::*;

/// Where the trim stands.
fn trim(flown: &Flown) -> f64 {
    flown.deck.suite.sensed.engine.pitch_trim.unwrap()
}

/// How far the trim runs in `seconds`, once what was asked before has reached the servos.
fn runs(flown: &mut Flown, seconds: f64) -> f64 {
    flown.fly(0.1);
    let before = trim(flown);
    flown.fly(seconds);
    trim(flown) - before
}

/// How far the switch, held nose up for a second, moves the trim.
fn switched(flown: &mut Flown) -> f64 {
    flown.fly(0.1);
    let before = trim(flown);
    flown.yoke.trim = 1;
    flown.fly(1.0);
    flown.yoke.trim = 0;
    flown.fly(0.1);
    trim(flown) - before
}

/// On the autopilot, and slowing down, for which the nose has to be held up.
fn slowing() -> Flown {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.engage_level();
    flown.hands.throttle *= 0.72;
    flown
}

/// 190-02291-02, sections 3 and 7.
#[test]
fn a_failed_trim_servo_moves_nothing_and_leaves_the_autopilot_engaged() {
    let mut flown = slowing();
    flown.deck.failures.fail(Failure::PitchTrim);
    let ran = runs(&mut flown, 60.0);
    assert!(ran.abs() < 0.001, "ran by itself: {ran}");
    assert!(flown.deck.suite.afcs.engaged);

    let moved = switched(&mut flown);
    assert!(moved.abs() < 0.001, "moved by the switch: {moved}");
    let afcs = &flown.deck.suite.afcs;
    assert!(!afcs.engaged, "the switch still disconnects");
    assert!(matches!(afcs.disconnect, Some(Disconnect::Manual(_))));
    flown.press(AfcsKey::Acknowledge);
    flown.press(AfcsKey::Autopilot);
    flown.fly(1.0);
    assert!(flown.deck.suite.afcs.engaged, "without the servo");

    flown.deck.failures.repair(Failure::PitchTrim);
    let moved = switched(&mut flown);
    assert!((0.04..0.07).contains(&moved), "repaired: {moved}");
}

/// 190-02291-02, section 7.
#[test]
fn on_the_ground_only_the_switch_trims() {
    let mut flown = slowing();
    flown.on_wheels = true;
    let ran = runs(&mut flown, 40.0);
    assert!(ran.abs() < 0.001, "ran by itself on the ground: {ran}");
    assert!(flown.deck.suite.afcs.engaged);
    flown.on_wheels = false;
    let ran = runs(&mut flown, 40.0);
    assert!(ran > 0.02, "in the air: {ran}");

    flown.on_wheels = true;
    let moved = switched(&mut flown);
    assert!((0.04..0.07).contains(&moved), "on the ground: {moved}");
}
