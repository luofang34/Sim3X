//! What the external navigator shows its crew beside its plan, on its own screen. None of it
//! reaches the display.

use serde::{Deserialize, Serialize};

use super::Reckoned;

/// What the external navigator shows beside its plan.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Advice {
    /// Seconds until the course beside its plan ends, once that is near.
    pub parallel_ends_s: Option<f64>,
    /// The aircraft is too low before the final approach fix.
    pub low_altitude: bool,
    /// Where it reckons it is, while it has no position.
    pub reckoned: Option<Reckoned>,
}
