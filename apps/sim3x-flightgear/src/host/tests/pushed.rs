//! The pilot's hand on the controls while envelope protection pushes against it.

use super::*;

const CONTROLS: [&str; 4] = ["aileron", "elevator", "aileron-trim", "elevator-trim"];

fn controls(together: &Together) -> [f64; 4] {
    CONTROLS.map(|name| {
        let node = format!("/controls/flight/{name}");
        together.flightgear.tree.number(&node).unwrap()
    })
}

/// The pilot moves the ailerons, and holds them there.
fn hold_ailerons(together: &mut Together, at: f64) {
    together.flightgear.tree.set("/controls/flight/aileron", at);
}

/// The pilot rolls into the limit of 45 degrees with a little aileron and goes on holding
/// it, by which the aircraft would soon lie on its side. The push goes on until the bank is
/// 30, and comes to rest between the two, where it is as strong as the hand.
fn pushed() -> Together {
    let mut together = Together::new();
    // The servos test themselves for a while after the power comes on.
    together.fly(10.0);
    assert!(together.host.suite().afcs.shown().protection.watches);
    hold_ailerons(&mut together, 0.15);
    let mut most = 0.0_f64;
    for _ in 0..375 {
        together.frame();
        most = most.max(together.flightgear.aircraft.roll_deg);
    }
    assert!(most > 45.0 && most < 50.0, "{most}");
    let bank = together.flightgear.aircraft.roll_deg;
    assert!((30.0..45.0).contains(&bank), "{bank}");
    together
}

#[test]
fn a_push_reaches_the_aircraft_and_leaves_the_pilots_hand_alone() {
    let mut together = pushed();
    let [aileron, elevator, aileron_trim, trim] = controls(&together);
    assert_eq!([aileron, elevator, trim], [0.15, -0.2, 0.0]);
    assert!(aileron_trim < -0.05, "{aileron_trim}");
    assert!(
        together
            .host
            .suite()
            .afcs
            .shown()
            .protection
            .push
            .roll
            .is_some()
    );

    hold_ailerons(&mut together, 0.0);
    together.fly(10.0);
    let bank = together.flightgear.aircraft.roll_deg;
    assert!(bank < 30.0, "{bank}");
    assert_eq!(controls(&together), [0.0, -0.2, 0.0, 0.0]);
    let moved = together.moved;
    together.fly(1.0);
    assert_eq!(together.moved, moved, "the pilot has them again");
}

/// Else the aircraft would fly on out of trim, with nobody there who knows of it.
#[test]
fn a_host_that_is_told_to_stop_takes_its_push_back() {
    let Together {
        host,
        mut flightgear,
        ..
    } = pushed();
    host.run_blocking(&AtomicBool::new(true)).unwrap();
    flightgear.take_controls_blocking();
    let trim = |name: &str| {
        let node = format!("/controls/flight/{name}");
        flightgear.tree.number(&node)
    };
    assert_eq!(trim("aileron-trim"), Some(0.0));
    assert_eq!(trim("elevator-trim"), Some(0.0));
    assert_eq!(trim("aileron"), Some(0.15));
}

/// Servos without power hold nothing. FlightGear would keep the trims where they were pushed.
#[test]
fn a_push_ends_with_the_electrical_power() {
    const VOLTS: &str = "/systems/electrical/volts";
    let mut together = pushed();
    together.flightgear.tree.set(VOLTS, 0.0);
    together.fly(0.4);
    let [aileron, _, aileron_trim, trim] = controls(&together);
    assert_eq!([aileron, aileron_trim, trim], [0.15, 0.0, 0.0]);
    together.fly(1.0);
    assert!(!together.host.suite().status.display.is_on());
    let moved = together.moved;
    together.fly(1.0);
    assert_eq!(together.moved, moved, "nothing more is sent");
}
