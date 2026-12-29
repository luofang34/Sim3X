//! What this display and the standby have in common: what the pilot sets on this one the standby
//! takes over, and the other way round. That is the altimeter setting, the heading or track that is
//! selected, and the selected altitude (190-01115-01 Rev. BA, sec. 2.1.1.24).

use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// Seconds a value that came from the standby is marked after it last changed.
const MARKED_S: f64 = 2.0;
/// Seconds the standby has to take over a value. One that has not by then does not follow.
const ANSWER_S: f64 = 2.0;
/// Values nearer to each other than this are the same: half the step of the altimeter setting,
/// inches of mercury. Headings and altitudes are whole numbers.
const SAME: f64 = 0.005;

/// What is under way between the two.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
enum Exchange {
    /// Nothing: whichever is changed next is the one to follow.
    #[default]
    Idle,
    /// The standby is to take over a value, and has not yet.
    Asking {
        /// The value.
        value: f64,
        /// Seconds left for it.
        left_s: f64,
    },
}

/// One value on both of them.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct CrossFill {
    /// The value here and that of the standby as they last were.
    known: Option<[Option<f64>; 2]>,
    exchange: Exchange,
    marked_s: f64,
}

/// All that they have in common.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct CrossFills {
    /// The altimeter setting, inches of mercury.
    pub baro: CrossFill,
    /// The selected heading or track, degrees magnetic.
    pub heading: CrossFill,
    /// The selected altitude, feet.
    pub altitude: CrossFill,
}

/// Whether the two are not alike. One that is not there is like no other.
fn differ(one: Option<f64>, other: Option<f64>) -> bool {
    match one.zip(other) {
        Some((one, other)) => (one - other).abs() > SAME,
        None => one.is_some() || other.is_some(),
    }
}

impl CrossFill {
    /// The value the standby is to take over, while it has not.
    #[must_use]
    pub fn asked(&self) -> Option<f64> {
        match self.exchange {
            Exchange::Idle => None,
            Exchange::Asking { value, .. } => Some(value),
        }
    }

    /// The value here is following that of the standby.
    #[must_use]
    pub fn follows(&self) -> bool {
        self.marked_s > 0.0
    }

    /// Compares `ours` with what the `standby` tells of its own after `dt_s`. Gives the value to
    /// take over here, if the standby's was changed. Values that differ without either having been
    /// changed are left as they are, but one that has none yet takes the other's.
    pub(super) fn step(
        &mut self,
        ours: Option<f64>,
        standby: Option<Option<f64>>,
        dt_s: f64,
    ) -> Option<f64> {
        self.marked_s = (self.marked_s - dt_s).max(0.0);
        let Some(theirs) = standby else {
            *self = Self::default();
            return None;
        };
        let [was_ours, was_theirs] = self.known.unwrap_or([ours, theirs]);
        self.known = Some([ours, theirs]);
        let is_new = differ(ours, was_ours) || theirs.is_none() && self.asked().is_none();
        if let (true, Some(value)) = (is_new, ours) {
            self.exchange = Exchange::Asking {
                value,
                left_s: ANSWER_S,
            };
            self.marked_s = 0.0;
        }
        if let Exchange::Asking { value, left_s } = self.exchange {
            // Until it has caught up, what it shows is an answer to an earlier turn of the
            // knob here.
            let left_s = left_s - dt_s;
            self.exchange = if differ(Some(value), theirs) && left_s > 0.0 {
                Exchange::Asking { value, left_s }
            } else {
                Exchange::Idle
            };
            return None;
        }
        let is_news = differ(theirs, was_theirs) && differ(theirs, ours);
        let taken = theirs.filter(|_| is_news || ours.is_none())?;
        self.known = Some([theirs, theirs]);
        self.marked_s = MARKED_S;
        Some(taken)
    }
}
