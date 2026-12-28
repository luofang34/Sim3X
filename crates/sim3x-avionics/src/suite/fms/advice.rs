//! What the external navigator shows its crew beside its plan, on its own screen. None of it
//! reaches the display.

use serde::{Deserialize, Serialize};

/// What the external navigator shows beside its plan.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Advice {
    /// Seconds until the course beside its plan ends, once that is near.
    pub parallel_ends_s: Option<f64>,
}
