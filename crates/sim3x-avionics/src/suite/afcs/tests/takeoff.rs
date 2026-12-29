//! The modes that the button for takeoff and going around brings.

use super::table::cruise;
use super::{Lateral, Vertical, modes, press};
use crate::demo::STEP_S;
use crate::suite::afcs::AfcsKey;

/// A constant pitch, the nose up, and level wings, on the ground as in the air (p. 317), and
/// the pitch is seven degrees (190-02291-02, section 7).
#[test]
fn takeoff_and_going_around_hold_the_nose_seven_degrees_up_and_the_wings_level() {
    for (on_ground, lateral, vertical) in [
        (true, Lateral::Takeoff, Vertical::Takeoff),
        (false, Lateral::GoAround, Vertical::GoAround),
    ] {
        let mut flier = cruise();
        if on_ground {
            flier.fault = |sensed| sensed.on_ground = true;
        }
        flier.roll_deg = 18.0;
        flier.pitch_deg = -3.0;
        flier.fly(STEP_S);
        press(&mut flier, AfcsKey::TakeoffGoAround);
        assert_eq!(modes(&flier), (lateral, vertical));
        flier.fly(6.0);
        // Faster or slower, higher or lower: the bars stay.
        for thrust in [0.3, 2.0] {
            flier.thrust = thrust;
            for _ in 0..10 {
                flier.fly(1.0);
                let asked = flier
                    .suite
                    .afcs
                    .director()
                    .and_then(|on| on.commands)
                    .unwrap();
                assert!(
                    (asked.pitch_deg - 7.0).abs() < 1e-6,
                    "{lateral:?} {asked:?}"
                );
                assert!(asked.roll_deg.abs() < 1e-6, "{lateral:?} {asked:?}");
            }
        }
        assert_eq!(modes(&flier), (lateral, vertical));
    }
}
