//! What stands on the page for a course beside the plan (190-01004-03 Rev. P, sec. 4.3.5).

use crate::navigator::Navigator;
use crate::plan::{Beside, ParallelTrack};

/// The page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelView {
    /// The course on it.
    pub track: ParallelTrack,
    /// What there is of it.
    pub beside: Beside,
}

impl ParallelView {
    /// Its title.
    pub const TITLE: &str = "Parallel Track";
    /// The names of its two keys.
    pub const KEYS: [&str; 2] = ["Direction", "Offset"];
    /// The name of its state.
    pub const STATE: &str = "Status";

    /// Its state in words. Those for a course that can be flown are of fig. 4-51, the others are
    /// ours.
    pub const fn state(&self) -> &'static str {
        match self.beside {
            Beside::Flown(_) => "Parallel track active",
            Beside::Possible => "Parallel track inactive",
            Beside::Impossible => "Parallel track not supported",
        }
    }
}

impl Navigator {
    pub(super) fn parallel_view(&self, track: ParallelTrack) -> ParallelView {
        ParallelView {
            track,
            beside: self.beside_the_plan(),
        }
    }
}
