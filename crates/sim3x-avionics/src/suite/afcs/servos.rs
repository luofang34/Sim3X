//! What the servos of an aircraft are to do, as those who move them take it.

use serde::{Deserialize, Serialize};

use super::{Afcs, Commands, EnvelopePush, Push, TrimDemand};
use avionics_afcs::shown::TrimShown;

/// Largest share of a control that the servos take against the pilot: enough to feel and to
/// fly back with, and less than an arm.
const PUSH_SHARE: f64 = 0.45;

/// What the servos are to do. The switch of the trim on the yoke is wired past the display.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct ServoCommands {
    /// Attitude to fly, while the autopilot is engaged.
    pub follow: Option<Commands>,
    /// Force to apply against the pilot at the edge of the envelope.
    pub push: EnvelopePush,
    /// The servo of the pitch trim has failed, or the director and the autopilot have and the
    /// electric trim with them: the switch on the yoke moves nothing.
    pub trim_dead: bool,
    /// The autopilot does not run the trim by itself while it flies: the trim is dead, or the
    /// aircraft is on the ground.
    pub auto_trim_dead: bool,
}

/// The share of a control that `push` takes: it grows with how far the limit is exceeded.
#[must_use]
pub fn share_of(push: &Push) -> f64 {
    // A strength that is no number gives none.
    if push.strength > 0.0 {
        PUSH_SHARE * push.strength.min(1.0)
    } else {
        0.0
    }
}

impl Afcs {
    /// What the servos are to do: follow the director, or push back at the envelope.
    #[must_use]
    pub fn servo_commands(&self) -> ServoCommands {
        let (demand, shown) = (self.demand(), self.shown());
        let trim_dead = !shown.has_attitude || shown.servos.trim == TrimShown::Failed;
        let rests = shown.is_engaged && demand.trim != TrimDemand::Automatic;
        ServoCommands {
            follow: demand.follow,
            push: demand.push,
            trim_dead,
            auto_trim_dead: trim_dead || rests,
        }
    }
}
