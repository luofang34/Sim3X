//! Envelope protection against the hand of a pilot, in FlightGear.

use sim3x_avionics::suite::afcs::{EnvelopePush, Push};

use super::*;

const LIMIT_DEG: f64 = 45.0;

/// Pushes back from a bank beyond the limit, harder with every degree, as protection does.
fn push_from(aircraft: &mut Aircraft) {
    let [bank, _] = aircraft.is;
    let push = (bank > LIMIT_DEG).then(|| Push {
        toward_deg: LIMIT_DEG - 5.0,
        strength: ((bank - LIMIT_DEG) / 10.0).min(1.0),
    });
    aircraft.asked.push = EnvelopePush {
        roll: push,
        pitch: None,
    };
}

/// Flies in the steps of the avionics, and gives the greatest bank.
fn guarded(aircraft: &mut Aircraft, seconds: f64) -> f64 {
    let mut most = 0.0_f64;
    for _ in 0..(seconds / DT_S) as usize {
        push_from(aircraft);
        aircraft.fly(DT_S);
        most = most.max(aircraft.is[0]);
    }
    most
}

/// Rolling with the ailerons an eighth over, from a trim that the pilot has set.
fn rolling(late: usize) -> Aircraft {
    let mut aircraft = Aircraft::at(100.0);
    aircraft.late = late;
    aircraft.controls.aileron = 0.05 + 0.125;
    aircraft.controls.trim = -0.1;
    aircraft.controls.elevator = -0.05;
    aircraft
}

/// Rolled into the limit and held there by the push.
fn pushed(late: usize) -> Aircraft {
    let mut aircraft = rolling(late);
    guarded(&mut aircraft, 12.0);
    assert!(aircraft.controls.aileron_trim < -0.05);
    aircraft
}

/// FlightGear shows its controls some lines later than they are sent.
#[test]
fn a_push_holds_the_bank_and_leaves_the_pilots_hand_alone() {
    for late in [0, 1, 4] {
        let mut free = rolling(late);
        free.fly(12.0);
        assert!(free.is[0] > 80.0, "{late}: {}", free.is[0]);

        let mut aircraft = rolling(late);
        let hand = aircraft.controls;
        let most = guarded(&mut aircraft, 12.0);
        assert!(most > LIMIT_DEG && most < 52.0, "{late}: {most}");
        let Controls {
            aileron, elevator, ..
        } = aircraft.controls;
        assert_eq!([aileron, elevator], [hand.aileron, hand.elevator]);
        assert!(aircraft.controls.aileron_trim < -0.05, "{late}");
        assert_eq!(aircraft.controls.trim, hand.trim, "nobody pushes the nose");

        // The pilot lets the wings come back.
        aircraft.controls.aileron = -0.05;
        guarded(&mut aircraft, 3.0);
        assert!(aircraft.is[0] < LIMIT_DEG - 5.0, "{}", aircraft.is[0]);
        let trims = [aircraft.controls.aileron_trim, aircraft.controls.trim];
        assert_eq!(trims, [hand.aileron_trim, hand.trim], "{late}");
        let sent = aircraft.sent;
        guarded(&mut aircraft, 1.0);
        assert_eq!(aircraft.sent, sent, "the pilot has them again");
    }
}

#[test]
fn a_pilot_can_overcome_the_push() {
    let mut aircraft = rolling(1);
    aircraft.controls.aileron = 1.0;
    let most = guarded(&mut aircraft, 3.0);
    assert!(most > 70.0, "{most}");
}

#[test]
fn a_nose_too_high_is_pushed_down_through_the_elevator_trim() {
    let mut aircraft = rolling(1);
    aircraft.controls.aileron = 0.05;
    aircraft.controls.elevator = -0.4;
    aircraft.asked.push.pitch = Some(Push {
        toward_deg: 5.0,
        strength: 1.0,
    });
    let hand = aircraft.controls;
    aircraft.fly(8.0);
    assert!((aircraft.is[1] - 5.0).abs() < 1.0, "{}", aircraft.is[1]);
    assert!(aircraft.controls.trim > hand.trim + 0.05);
    assert_eq!(aircraft.controls.elevator, hand.elevator);
    // The trim switch goes on working: what it adds stays, and the push does not.
    aircraft.tree.set("/sim3x/yoke/trim", 1);
    aircraft.fly(0.5);
    aircraft.tree.set("/sim3x/yoke/trim", 0);
    aircraft.asked.push = EnvelopePush::default();
    aircraft.fly(0.2);
    let trimmed = aircraft.controls.trim - hand.trim;
    assert!((trimmed + 0.03).abs() < 0.002, "{trimmed}");
}

#[test]
fn an_autopilot_that_engages_out_of_a_push_takes_all_controls_as_they_are() {
    for late in [0, 4] {
        let mut aircraft = pushed(late);
        let all = |at: Controls| [at.aileron + at.aileron_trim, at.elevator + at.trim];
        let before = all(aircraft.controls);
        aircraft.asked = ServoCommands::default();
        aircraft.follow(aircraft.is[0], aircraft.is[1]);
        aircraft.fly(DT_S * (late + 1) as f64);
        let after = all(aircraft.controls);
        for (before, after) in before.into_iter().zip(after) {
            assert!((after - before).abs() < 0.05, "{late}: {before} {after}");
        }
        aircraft.follow(0.0, 2.0);
        aircraft.fly(20.0);
        assert!(aircraft.is[0].abs() < 0.3, "{}", aircraft.is[0]);
        assert_eq!(aircraft.controls.aileron_trim, 0.0);
    }
}

/// The button takes the power from the servos: the trims are back at once.
#[test]
fn the_held_disconnect_button_ends_a_push() {
    let mut aircraft = pushed(2);
    aircraft.tree.set("/sim3x/yoke/disconnect", 1);
    aircraft.fly(DT_S * 3.0);
    assert_eq!(aircraft.controls.aileron_trim, 0.0);
    assert_eq!(aircraft.controls.trim, -0.1);
}

/// The host lost sight of FlightGear, or is told to stop.
#[test]
fn a_push_that_is_broken_off_is_taken_back() {
    let mut aircraft = pushed(1);
    let hand = [0.0, -0.1];
    let mut stopped = aircraft.servos.clone();
    let last = stopped.let_go().unwrap();
    assert_eq!(last.line(), "0.000000\t-0.100000\n");
    assert_eq!(stopped.let_go(), None);

    aircraft.servos.rest();
    aircraft.asked.push = EnvelopePush::default();
    aircraft.fly(DT_S * 3.0);
    let trims = [aircraft.controls.aileron_trim, aircraft.controls.trim];
    assert_eq!(trims, hand);
}

/// A force that is no number is none.
#[test]
fn a_push_without_a_strength_moves_nothing() {
    for strength in [f64::NAN, -1.0, 0.0] {
        let mut aircraft = rolling(0);
        aircraft.controls.aileron = 0.05;
        aircraft.asked.push.roll = Some(Push {
            toward_deg: 0.0,
            strength,
        });
        aircraft.is[0] = 50.0;
        aircraft.fly(1.0);
        assert_eq!(aircraft.controls.aileron_trim, 0.0, "{strength}");
    }
}
