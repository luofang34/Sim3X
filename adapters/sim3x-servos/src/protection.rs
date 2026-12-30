//! The push of envelope protection.

use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::afcs::{EnvelopePush, share_of};

use crate::Gains;
use crate::law::Step;

/// A smaller share of a control than this nobody feels. The avionics end a push only inside the
/// limit, which a bank that their weakest push brings there comes ever nearer to and may never
/// reach. The servos have let go by then, or the pilot would not have the controls alone again.
const LEAST: f64 = 0.001;

/// The servos while envelope protection pushes against the pilot's hand. They take a part of
/// each control that grows with how far the limit is exceeded, and the hand keeps the rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Protection {
    gains: Gains,
    /// The bank and the pitch a step ago, while they push.
    before: Option<[f64; 2]>,
    /// What has added up with time.
    held: [f64; 2],
    /// The largest share of a control they take, whatever is asked.
    limit: f64,
}

impl Protection {
    /// Servos that do not push yet.
    #[must_use]
    pub const fn new(gains: Gains) -> Self {
        Self {
            gains,
            before: None,
            held: [0.0; 2],
            limit: 1.0,
        }
    }

    /// The same, but never with more than the share `limit` of a control.
    #[must_use]
    pub const fn limited(self, limit: f64) -> Self {
        Self { limit, ..self }
    }

    /// What is to be added to the ailerons and the elevator for `dt_s`, right and nose up
    /// positive, as the avionics that read `sensed` have `asked`. Gives nothing while there is
    /// no push that could be felt, and never on the ground: with the ground lower in the database than it is, the
    /// avionics take an aircraft that is parked for one that flies too slowly.
    pub fn push(&mut self, asked: &EnvelopePush, sensed: &Sensed, dt_s: f64) -> Option<[f64; 2]> {
        let step = Step::of(sensed, self.before, &self.gains, dt_s);
        let asked = [asked.roll, asked.pitch];
        let most = asked.map(|push| push.as_ref().map_or(0.0, share_of).min(self.limit));
        let is_felt = most.iter().any(|share| *share >= LEAST);
        let Some(step) = step.filter(|_| is_felt && !sensed.on_ground) else {
            *self = Self::new(self.gains).limited(self.limit);
            return None;
        };
        let [roll, pitch] = asked.map(|push| push.map(|push| push.toward_deg));
        let [is_roll, is_pitch] = step.is;
        let to = [roll.unwrap_or(is_roll), pitch.unwrap_or(is_pitch)];
        self.before = Some(step.is);
        Some(step.toward(to, &self.gains, &mut self.held, most))
    }
}
