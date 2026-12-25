//! The autopilot's words for the servos, and the simulator's.

use sim_avionics_bay::{AxisDemand, ServoDemand, ServoReport, TrimSwitch, YokeButtons};
use sim3x_avionics::sensed::{Servos, Yoke};
use sim3x_avionics::suite::afcs::{Push, ServoCommands};

/// Largest share of a control that envelope protection takes: enough to feel and to fly
/// back with, and less than a pilot's arm.
const PUSH_SHARE: f64 = 0.45;

/// What the avionics have `asked`, and the buttons held on the `yoke`, as the aircraft's
/// servos take it.
#[must_use]
pub fn servo_demand(asked: &ServoCommands, yoke: Yoke) -> ServoDemand {
    let follow = asked.follow;
    let axis = |push: Option<Push>, held: Option<f64>| match (held, push) {
        (Some(held), push) => Some(AxisDemand {
            attitude_deg: push.map_or(held, |push| push.toward_deg),
            share: 1.0,
        }),
        // The force grows with how far the limit is exceeded.
        (None, Some(push)) => Some(AxisDemand {
            attitude_deg: push.toward_deg,
            share: PUSH_SHARE * push.strength,
        }),
        (None, None) => None,
    };
    ServoDemand {
        roll: axis(asked.push.roll, follow.map(|to| to.roll_deg)),
        pitch: axis(asked.push.pitch, follow.map(|to| to.pitch_deg)),
        auto_trim: follow.is_some(),
        yoke: YokeButtons {
            disconnect: yoke.disconnect,
            trim: match yoke.trim {
                _ if asked.trim_dead => TrimSwitch::Released,
                0 => TrimSwitch::Released,
                1.. => TrimSwitch::NoseUp,
                _ => TrimSwitch::NoseDown,
            },
        },
    }
}

/// What the servos `tell`, as the avionics take it while the `yoke`'s buttons are held so.
#[must_use]
pub const fn servos_told(tell: ServoReport, yoke: Yoke) -> Servos {
    Servos {
        available: tell.ready,
        disconnect_held: yoke.disconnect,
        pitch_effort: tell.pitch_effort,
        trim_switch: yoke.trim != 0,
        trim_failed: tell.trim_failed,
    }
}
