//! Limits asked from both of their sides, close to where the pilot's guide has them.

use super::table::{cruise, select_altitude, until_vertical};
use super::*;
use crate::demo::STEP_S;
use crate::suite::afcs::{AutopilotStatus, EnvelopePush, Push};

/// The guide has one push for either side: toward the bank of 30 degrees at which it lets go,
/// as strong to the left as to the right.
#[test]
fn a_bank_to_the_left_is_pushed_back_as_one_to_the_right() {
    let push_at = |roll_deg: f64| -> Push {
        let mut flier = cruise();
        flier.hands = Some([roll_deg, 3.0]);
        flier.roll_deg = roll_deg;
        flier.fly(STEP_S);
        flier.suite.afcs.shown().protection.push.roll.unwrap()
    };
    for bank_deg in [46.0, 50.0, 61.0] {
        let (right, left) = (push_at(bank_deg), push_at(-bank_deg));
        assert!((right.toward_deg - 30.0).abs() < 1e-9, "{right:?}");
        assert!((left.toward_deg + 30.0).abs() < 1e-9, "{left:?}");
        assert!((left.strength - right.strength).abs() < 1e-9);
    }
}

#[test]
fn a_bank_of_less_than_six_degrees_is_levelled_and_a_greater_one_held() {
    for (bank_deg, held_deg) in [(5.5, 0.0), (-5.5, 0.0), (6.5, 6.5), (-6.5, -6.5)] {
        let mut flier = Flier::at(270.0, 20.0, 90.0);
        flier.hands = Some([bank_deg, 2.0]);
        flier.roll_deg = bank_deg;
        flier.fly(0.1);
        press(&mut flier, AfcsKey::Autopilot);
        flier.hands = None;
        flier.fly(10.0);
        let bank = flier.roll_deg;
        assert!((bank - held_deg).abs() < 0.3, "{bank_deg} held {bank}");
    }
}

/// The capture ends and the holding begins fifty feet before the altitude, from below as
/// from above.
#[test]
fn a_captured_altitude_is_held_from_fifty_feet_on() {
    for (selected_ft, wheel, thrust) in [(4_000.0, 8, 1.3), (2_000.0, -8, -1.0)] {
        let mut flier = cruise();
        select_altitude(&mut flier, selected_ft);
        flier.thrust += thrust;
        for key in [AfcsKey::Autopilot, AfcsKey::VerticalSpeed] {
            press(&mut flier, key);
        }
        press(&mut flier, AfcsKey::Wheel(wheel));
        until_vertical(&mut flier, 200.0, Vertical::SelectedCapture);
        let left_ft = |flier: &Flier| (selected_ft - flier.altitude_ft).abs();
        assert!(left_ft(&flier) > 70.0, "{}", left_ft(&flier));
        until_vertical(&mut flier, 60.0, Vertical::Altitude);
        let left = left_ft(&flier);
        assert!(
            (47.0..=50.5).contains(&left),
            "{left} ft before the altitude"
        );
    }
}

/// A descent ends as a climb to the selected altitude does.
#[test]
fn the_target_of_a_descent_is_held_from_fifty_feet_on() {
    let mut flier = super::table::descent(1_500.0);
    until_vertical(&mut flier, 1_200.0, Vertical::Descent);
    flier.thrust -= 0.8;
    until_vertical(&mut flier, 700.0, Vertical::DescentCapture);
    until_vertical(&mut flier, 60.0, Vertical::Altitude);
    let left = flier.altitude_ft - 2_000.0;
    assert!((47.0..=50.5).contains(&left), "{left} ft before the target");
}

#[test]
fn the_autopilot_let_go_of_by_hand_is_told_for_five_seconds() {
    let mut flier = cruise();
    press(&mut flier, AfcsKey::Autopilot);
    flier.fly(1.0);
    press(&mut flier, AfcsKey::Disconnect);
    flier.fly(4.9);
    assert_eq!(
        AutopilotStatus::from(&flier.suite.afcs.shown()),
        AutopilotStatus::Disengaged
    );
    flier.fly(0.2);
    assert_eq!(
        AutopilotStatus::from(&flier.suite.afcs.shown()),
        AutopilotStatus::Off
    );
}

/// Five seconds of the button, and only in the air.
#[test]
fn protection_is_turned_off_by_five_seconds_of_the_button_in_the_air() {
    let off = |on_ground: bool, seconds: f64| {
        let mut flier = cruise();
        if on_ground {
            flier.fault = |sensed| sensed.on_ground = true;
            flier.fly(0.1);
        }
        flier.servos.disconnect_held = true;
        flier.fly(seconds);
        flier.servos.disconnect_held = false;
        flier.fly(0.1);
        let alerts = &flier.suite.alerts.crew;
        let told = alerts.iter().any(|alert| alert.text == "ESP OFF");
        assert_eq!(told, !flier.suite.afcs.shown().protection.is_on);
        told
    };
    assert_eq!([off(false, 4.8), off(false, 5.2)], [false, true]);
    assert!(
        !off(true, 6.0),
        "on the ground the button does nothing to it"
    );
}

/// A shorter push only interrupts it (p. 285): the force is away while the button is held and
/// there again after it, as often as that is done.
#[test]
fn a_shorter_push_of_the_button_only_interrupts_protection() {
    let mut flier = cruise();
    flier.hands = Some([55.0, 3.0]);
    flier.roll_deg = 55.0;
    let pushes =
        |flier: &Flier| flier.suite.afcs.shown().protection.push != EnvelopePush::default();
    flier.fly(1.0);
    assert!(pushes(&flier));
    for time in 0..3 {
        flier.servos.disconnect_held = true;
        flier.fly(4.5);
        assert!(!pushes(&flier), "held for the {time}. time");
        flier.servos.disconnect_held = false;
        flier.fly(0.5);
        assert!(pushes(&flier), "let go for the {time}. time");
        assert!(flier.suite.afcs.shown().protection.is_on);
    }
}
