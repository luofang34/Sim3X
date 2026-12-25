//! The first flight after the power came on.

use serde::{Deserialize, Serialize};

/// Watches for the first start of the engine or takeoff since the power came on.
///
/// The power can come on when the engine runs already, and in the air after it failed there.
/// So only what was seen to begin counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) struct FirstStart {
    /// It has been.
    over: bool,
    /// The engine stood still when it was last looked at.
    stood: bool,
    /// The aircraft was seen on the ground and not in a flight.
    waited: bool,
}

impl FirstStart {
    /// Whether it is now. The engine `runs`, if anything tells.
    pub(super) fn is_now(&mut self, runs: Option<bool>, on_ground: bool, flying: bool) -> bool {
        if self.over {
            return false;
        }
        // An engine started again in the air begins no flight.
        let started = self.stood && on_ground && runs == Some(true);
        let took_off = self.waited && flying;
        self.stood = runs.map_or(self.stood, |runs| !runs);
        self.waited |= on_ground && !flying;
        self.over = started || took_off;
        self.over
    }
}
