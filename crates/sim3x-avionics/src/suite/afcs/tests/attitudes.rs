//! The attitudes in which the servos take the controls: 50 degrees of pitch and 75 of bank,
//! by the supplement of the autopilot, p. 7-3 and 7-7.

use super::*;
use crate::demo::{STEP_S, steps_in};
use crate::refusal::{DirectorRefusal, Refusal};
use crate::suite::afcs::EnvelopePush;

/// Pitches and banks, and whether they lie within the limits.
const ATTITUDES: [([f64; 2], bool); 8] = [
    ([49.0, 0.0], true),
    ([51.0, 0.0], false),
    ([-49.0, 0.0], true),
    ([-51.0, 0.0], false),
    ([0.0, 74.0], true),
    ([0.0, 76.0], false),
    ([0.0, -74.0], true),
    ([0.0, -76.0], false),
];

/// Held by hand at the pitch and the bank of `attitude_deg`.
fn held(attitude_deg: [f64; 2]) -> Flier {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    put(&mut flier, attitude_deg);
    flier
}

fn put(flier: &mut Flier, [pitch_deg, roll_deg]: [f64; 2]) {
    flier.hands = Some([roll_deg, pitch_deg]);
    flier.pitch_deg = pitch_deg;
    flier.roll_deg = roll_deg;
    flier.fly(STEP_S);
}

#[test]
fn it_is_engaged_only_within_50_degrees_of_pitch_and_75_of_bank() {
    for (attitude, within) in ATTITUDES {
        for key in [AfcsKey::Autopilot, AfcsKey::Level] {
            let mut flier = held(attitude);
            let asked = flier.ask(Command::Afcs(key));
            let refused = Err(Refusal::Director(DirectorRefusal::TooSteep));
            let wanted = if within { Ok(()) } else { refused };
            assert_eq!(asked, wanted, "{key:?} {attitude:?}");
            assert_eq!(
                flier.suite.afcs.is_engaged(),
                within,
                "{key:?} {attitude:?}"
            );
        }
    }
}

/// Thrown beyond them it lets go by itself, which the crew has to acknowledge. The director
/// stays on.
#[test]
fn it_disconnects_beyond_them_and_not_before() {
    for (attitude, within) in ATTITUDES {
        let mut flier = Flier::at(270.0, 20.0, 90.0);
        press(&mut flier, AfcsKey::Autopilot);
        put(&mut flier, attitude);
        let afcs = &flier.suite.afcs;
        assert_eq!(afcs.is_engaged(), within, "{attitude:?}");
        let by_itself = afcs.disconnected().map(|how| how.by_itself);
        assert_eq!(by_itself, (!within).then_some(true), "{attitude:?}");
        assert!(afcs.director().is_some());
        assert_eq!(heard(&flier, Sound::Disconnect), !within, "{attitude:?}");
    }
}

/// Protection pushes back out to there, and beyond it neither pushes nor levels.
#[test]
fn it_is_not_pushed_back_from_beyond_them() {
    for (attitude, within) in ATTITUDES {
        let flier = held(attitude);
        let pushes = flier.suite.afcs.shown().protection.push != EnvelopePush::default();
        assert_eq!(pushes, within, "{attitude:?}");
    }
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    for _ in 0..steps_in(7.5) {
        flier.altitude_ft = 3_000.0;
        put(&mut flier, [0.0, 76.0]);
        flier.fly(STEP_S);
        assert!(!flier.suite.afcs.is_engaged());
    }
}
