//! The level that the servos fly by, beside that of the avionics.

use sim3x_avionics::sensed::Attitude;
use sim3x_avionics::suite::afcs::Commands;

/// The difference is made good over this long, seconds: slowly beside the climbs that the servos
/// follow meanwhile.
const OVER_S: f64 = 10.0;
/// How long the aircraft is behind what its servos are asked for, seconds, as measured in climbs
/// and captures.
const BEHIND_S: f64 = 0.5;
/// An aircraft that is farther than this from the pitch it should have come to is held there by
/// something else, degrees: what is beyond says nothing of the levels.
const STEADY_DEG: f64 = 2.0;
/// The most that is made good, degrees. Farther apart one of the two is wrong.
const MOST_DEG: f64 = 3.0;

/// How much more pitch the servos have to be asked for than the avionics want.
///
/// The avionics close their loops on the attitude of their own reference. The servos of the
/// aircraft are flown by its flight controller, which has an inertial unit of its own and tells
/// the level by that. Without this an altitude would be held as far off as it takes the director
/// to ask for the difference. A bank is left alone: a heading corrects it by a fraction of a
/// degree, and which of the two references is the wrong one nobody knows.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct ServoReference {
    more_deg: f64,
    /// The pitch the aircraft should have come to by now.
    due_deg: Option<f64>,
}

impl ServoReference {
    /// What the servos are to be asked for, so that the avionics, which see the attitude `is`,
    /// come to see what they `want`. While they want nothing nothing is learnt, and what was is
    /// forgotten.
    pub(crate) fn asks(
        &mut self,
        want: Option<Commands>,
        is: Option<Attitude>,
        dt_s: f64,
    ) -> Option<Commands> {
        let Some((want, is)) = want.zip(is) else {
            *self = Self::default();
            return want;
        };
        let was_deg = self.due_deg.unwrap_or(is.pitch_deg);
        let due_deg = was_deg + (want.pitch_deg - was_deg) * (dt_s / BEHIND_S).min(1.0);
        self.due_deg = Some(due_deg);
        let off_deg = (due_deg - is.pitch_deg).clamp(-STEADY_DEG, STEADY_DEG);
        self.more_deg = (self.more_deg + off_deg * dt_s / OVER_S).clamp(-MOST_DEG, MOST_DEG);
        Some(Commands {
            pitch_deg: want.pitch_deg + self.more_deg,
            ..want
        })
    }
}
