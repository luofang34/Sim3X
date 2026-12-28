//! The last seconds before a turn: navigator's guide, "Flying the LPV Approach".

use serde::{Deserialize, Serialize};

use crate::sensed::GpsFix;

use super::{Navigation, Sequence};

/// The turn is counted down from so many seconds before it.
const COUNTED_S: u8 = 10;

/// A turn that comes soon.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TurnAhead {
    /// So many whole seconds until it begins.
    pub in_s: u8,
    /// The true course behind it, degrees, where it leads to another leg.
    pub course_deg: Option<f64>,
}

impl Navigation {
    /// The turn that the line of the plan makes in the next seconds, on a straight one.
    pub(super) fn turn_ahead(&self, fix: &GpsFix) -> Option<TurnAhead> {
        let flown = self.flown.as_ref();
        let flown = flown.filter(|_| self.sequence == Sequence::Running)?;
        let bends = |in_s: u8| {
            let ahead_nm = fix.ground_speed_kt * f64::from(in_s) / 3_600.0;
            flown.radius_ahead_nm(fix.at, ahead_nm).is_some()
        };
        let in_s = (0..=COUNTED_S).find(|in_s| bends(*in_s))?;
        let to = self.leg.as_ref()?.to.place();
        let next = self.next_leg()?.figures(to, true);
        (in_s > 0).then_some(TurnAhead {
            in_s,
            course_deg: next.course_deg,
        })
    }
}
