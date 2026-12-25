//! The dial of the accelerometer.

use serde::{Deserialize, Serialize};

/// The dial of the accelerometer, as whoever installs the display sets it. Without red and
/// yellow lines it has no coloured bands.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoadDial {
    /// Ends of its scale, g.
    pub scale_g: [f64; 2],
    /// Its red lines: the loads the aircraft must stay between, g.
    pub red_g: Option<[f64; 2]>,
    /// Its yellow lines: the loads that are normal lie between them, g.
    pub yellow_g: Option<[f64; 2]>,
}
