//! A course beside the plan (sec. 4.3.5).

use sim3x_lines::{Refused, Seconds};

use crate::choices::choices;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;

use super::{PlanNumber, PlanPage, PlanRequest};

/// How far beside the plan such a course can lie, nautical miles.
const REACH_NM: core::ops::RangeInclusive<f64> = 1.0..=99.0;

choices!(
    /// A side of the way, as the aircraft flies it.
    Hand {
        /// To the right.
        Right => "Right",
        /// To the left.
        Left => "Left",
    }
);

/// Where a course beside the plan lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelTrack {
    /// On which side of the plan.
    pub side: Hand,
    /// How far from it, nautical miles.
    pub miles: u8,
}

impl ParallelTrack {
    /// What stands on the page when it is opened: that of fig. 4-51, which is assumed to be so
    /// always.
    const FIRST: Self = Self {
        side: Hand::Right,
        miles: 2,
    };
}

/// Why such a course cannot go on along the next leg (sec. 17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelLimit {
    /// It is of a type that has none.
    Leg,
    /// The plan turns too sharply.
    Turn,
    /// It is one of an approach, behind the fix at which that begins.
    Approach,
}

/// How a course beside the plan ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelEnd {
    /// The time until then.
    pub left: Seconds,
    /// Why, unless the plan ends too.
    pub limit: Option<ParallelLimit>,
}

/// What there is of a course beside the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beside {
    /// The aircraft flies there. This tells of its end once that is close.
    Flown(Option<ParallelEnd>),
    /// The one [that the crew looks at](Navigator::parallel_track) can be flown.
    Possible,
    /// It cannot, by the legs of the plan, or nobody looks at one.
    Impossible,
}

/// A touch of the page for such a course.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelTouch {
    /// 'Direction', which changes the side.
    Side,
    /// 'Offset'.
    Miles,
    /// 'Activate'.
    Activate,
}

impl Navigator {
    /// The course beside the plan at which the crew looks and which is not flown yet. The unit
    /// has to be told whether it [could be](Beside::Possible).
    pub const fn parallel_track(&self) -> Option<ParallelTrack> {
        match self.session.pages.shown {
            Page::Plan(PlanPage::Parallel(track)) => Some(track),
            _ => None,
        }
    }

    pub(crate) fn beside_the_plan(&self) -> Beside {
        self.plan().map_or(Beside::Impossible, |plan| plan.beside)
    }

    /// How the one that is flown ends, once that is close.
    pub(crate) fn parallel_end(&self) -> Option<ParallelEnd> {
        match self.beside_the_plan() {
            Beside::Flown(end) => end,
            Beside::Possible | Beside::Impossible => None,
        }
    }

    /// Why it does.
    pub(crate) fn parallel_limit(&self) -> Option<ParallelLimit> {
        self.parallel_end()?.limit
    }

    /// The key of the menu opens the page, or ends the course that is flown.
    pub(super) fn open_parallel(&mut self) -> Result<(), Refused> {
        if let Beside::Flown(_) = self.beside_the_plan() {
            return self.request(PlanRequest::Parallel(None));
        }
        self.open(PlanPage::Parallel(ParallelTrack::FIRST));
        Ok(())
    }

    pub(super) fn touch_parallel(
        &mut self,
        track: ParallelTrack,
        touch: ParallelTouch,
    ) -> Result<(), Refused> {
        match touch {
            ParallelTouch::Side => {
                let side = match track.side {
                    Hand::Left => Hand::Right,
                    Hand::Right => Hand::Left,
                };
                self.show_parallel(ParallelTrack { side, ..track });
            }
            ParallelTouch::Miles => {
                self.open_number(PlanNumber::Offset, Some(f64::from(track.miles)));
            }
            ParallelTouch::Activate if self.beside_the_plan() == Beside::Possible => {
                return self.request(PlanRequest::Parallel(Some(track)));
            }
            ParallelTouch::Activate => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    fn show_parallel(&mut self, track: ParallelTrack) {
        if let Page::Plan(PlanPage::Parallel(shown)) = &mut self.session.pages.shown {
            *shown = track;
        }
    }

    /// 'Enter' on the keypad for the distance.
    pub(super) fn enter_offset(&mut self, entry: &NumberEntry) -> Result<(), Refused> {
        let miles = entry.value().ok_or(Refused::KeyInhibited)?;
        if !REACH_NM.contains(&miles) {
            return Err(Refused::ValueOutOfRange);
        }
        self.session.pages.back();
        if let Some(track) = self.parallel_track() {
            self.show_parallel(ParallelTrack {
                miles: miles as u8,
                ..track
            });
        }
        Ok(())
    }
}
