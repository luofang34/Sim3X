//! The autopilot's words for the servos, and the simulator's.

use sim_avionics_bay::{AxisDemand, ServoDemand, ServoReport, ServoState, TrimSwitch, YokeButtons};
use sim3x_avionics::sensed::{Servos, Yoke};
use sim3x_avionics::suite::afcs::{Push, ServoCommands, share_of};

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
        (None, Some(push)) => Some(AxisDemand {
            attitude_deg: push.toward_deg,
            share: share_of(&push),
        }),
        (None, None) => None,
    };
    ServoDemand {
        roll: axis(asked.push.roll, follow.map(|to| to.roll_deg)),
        pitch: axis(asked.push.pitch, follow.map(|to| to.pitch_deg)),
        auto_trim: follow.is_some() && !asked.auto_trim_dead,
        // The avionics have no yaw damper to ask for.
        yaw_damper: false,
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
/// The autopilot flies both axes, so it is available when the servos of both are ready.
#[must_use]
pub fn servos_told(tell: ServoReport, yoke: Yoke) -> Servos {
    let ready = |servo: Option<ServoState>| servo.is_some_and(|servo| servo.ready && !servo.failed);
    Servos {
        available: ready(tell.roll) && ready(tell.pitch),
        // Why servos are not ready the simulator does not say.
        unpowered: false,
        disconnect_held: yoke.disconnect,
        pitch_effort: tell.pitch.and_then(|servo| servo.effort).unwrap_or(0.0),
        trim_switch: yoke.trim != 0,
        trim_failed: tell.trim.is_some_and(|motor| motor.failed),
    }
}
