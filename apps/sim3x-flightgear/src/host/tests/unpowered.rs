//! An aircraft that loses its electrical power in flight. Its gyros are electrical, and what
//! they read stands still.

use sim3x_avionics::command::Select;
use sim3x_avionics::suite::afcs::AfcsKey;

use super::*;

const VOLTS: &str = "/systems/electrical/volts";
const GYROS: [&str; 3] = [
    "/orientation/pitch-deg",
    "/orientation/roll-deg",
    "/orientation/heading-magnetic-deg",
];

/// Flies `seconds` without power, and gives the farthest the nose went from level flight.
fn fly_unpowered(together: &mut Together, seconds: f64) -> f64 {
    let stood = GYROS.map(|node| together.flightgear.tree.number(node).unwrap());
    let mut farthest: f64 = 0.0;
    for _ in 0..(seconds / FRAME_S).round() as u32 {
        together.flightgear.fly(FRAME_S);
        for (node, value) in GYROS.iter().zip(stood) {
            together.flightgear.tree.set(node, value);
        }
        together.flightgear.tree.set(VOLTS, 0.0);
        together.flightgear.send();
        if together.step() == Stepped::Moved {
            together.flightgear.take_controls_blocking();
        }
        farthest = farthest.max((together.flightgear.aircraft.pitch_deg - 2.0).abs());
    }
    farthest
}

#[test]
fn servos_without_power_do_not_follow_an_attitude_that_stands_still() {
    let mut together = Together::new();
    together.flightgear.tree.set(VOLTS, 28.0);
    together.fly(11.0);
    for command in [
        Command::Select(Select::Altitude(5_000.0)),
        Command::Afcs(AfcsKey::Autopilot),
        Command::Afcs(AfcsKey::VerticalSpeed),
        Command::Afcs(AfcsKey::Wheel(7)),
    ] {
        together.press(command);
    }
    together.until(5, |suite| suite.afcs.is_engaged());
    // The nose is on its way up.
    together.fly(0.6);
    let farthest = fly_unpowered(&mut together, 12.0);
    assert!(farthest < 12.0, "{farthest}");
    let dark = together.shown();
    assert!(!dark.status.display.is_on() && !dark.afcs.is_engaged());

    together.flightgear.tree.set(VOLTS, 24.0);
    let back = together.until(5, |suite| suite.status.display.is_on());
    assert!(!back.afcs.is_engaged() && back.sensed.attitude.is_none());
    assert!(back.status.aligning, "the reference finds its level anew");
}
