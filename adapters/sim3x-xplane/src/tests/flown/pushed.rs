//! Envelope protection against the hand of a pilot, in X-Plane.

use sim3x_avionics::suite::afcs::{EnvelopePush, Push};

use super::*;

const LIMIT_DEG: f64 = 45.0;

/// Flies in the steps of the avionics, which push back from a bank beyond the limit, harder with
/// every degree. Gives the greatest bank.
fn guarded(aircraft: &mut Aircraft, seconds: f64) -> f64 {
    let mut most = 0.0_f64;
    for _ in 0..(seconds / DT_S) as usize {
        let [bank, _] = aircraft.is;
        aircraft.asked.push.roll = (bank > LIMIT_DEG).then(|| Push {
            toward_deg: LIMIT_DEG - 5.0,
            strength: ((bank - LIMIT_DEG) / 10.0).min(1.0),
        });
        aircraft.fly(DT_S);
        most = most.max(aircraft.is[0]);
    }
    most
}

/// The pilot rolls with `aileron` more than the wings need to stay level.
fn rolling(aileron: f64) -> Aircraft {
    let mut aircraft = Aircraft::new();
    aircraft.yoke[0] += aileron;
    aircraft
}

fn is_let_go(aircraft: &Aircraft) -> bool {
    [OVERRIDE, ROLL, PITCH].map(|path| aircraft.datarefs.get(path)) == [0.0; 3]
}

#[test]
fn a_push_holds_the_bank_until_the_hand_gives_way() {
    let mut free = rolling(0.125);
    free.fly(12.0);
    assert!(free.is[0] > 80.0, "{}", free.is[0]);

    let mut aircraft = rolling(0.125);
    let most = guarded(&mut aircraft, 12.0);
    assert!(most > LIMIT_DEG && most < 52.0, "{most}");
    let [roll, pitch] = aircraft.servo();
    assert!(roll < -0.05 && pitch == 0.0, "{roll} {pitch}");
    assert_eq!(aircraft.datarefs.get(TRIM), 0.0, "nobody turned the wheel");

    aircraft.yoke[0] = -0.05;
    guarded(&mut aircraft, 3.0);
    assert!(aircraft.is[0] < LIMIT_DEG, "{}", aircraft.is[0]);
}

#[test]
fn a_pilot_can_overcome_the_push() {
    let mut aircraft = rolling(0.95);
    let most = guarded(&mut aircraft, 3.0);
    assert!(most > 70.0, "{most}");
    assert!(aircraft.servo()[0] >= -0.4501, "{:?}", aircraft.servo());
}

/// The pilot disconnects: nothing is sent any more, by which the host lets go of the servos.
#[test]
fn the_held_disconnect_button_ends_a_push_at_once() {
    let mut aircraft = rolling(0.125);
    guarded(&mut aircraft, 12.0);
    assert_ne!(aircraft.asked.push, EnvelopePush::default());
    aircraft.held.disconnect = true;
    let sent = aircraft.sent;
    aircraft.fly(DT_S);
    assert_eq!(aircraft.sent, sent);
}

/// The trim motor alone does not keep the servos at the controls.
#[test]
fn a_push_that_ends_while_the_pilot_trims_is_let_go_of() {
    let mut aircraft = rolling(0.125);
    guarded(&mut aircraft, 12.0);
    aircraft.held.trim = 1;
    aircraft.fly(DT_S);
    assert!(aircraft.servo()[0] < 0.0 && aircraft.datarefs.get(TRIM) > 0.0);
    aircraft.asked.push = EnvelopePush::default();
    aircraft.fly(DT_S);
    assert!(is_let_go(&aircraft));
}

#[test]
fn an_autopilot_that_engages_out_of_a_push_takes_over_where_it_is() {
    let mut aircraft = rolling(0.125);
    guarded(&mut aircraft, 12.0);
    let [before, _] = aircraft.servo();
    aircraft.asked = ServoCommands::default();
    aircraft.follow(aircraft.is[0], aircraft.is[1]);
    aircraft.fly(DT_S);
    let [after, _] = aircraft.servo();
    assert!((after - before).abs() < 0.05, "{before} {after}");
    aircraft.follow(0.0, 2.0);
    aircraft.fly(20.0);
    assert!(aircraft.is[0].abs() < 0.5, "{}", aircraft.is[0]);
}
