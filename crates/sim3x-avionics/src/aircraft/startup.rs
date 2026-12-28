//! The page that power comes on with.

use serde::{Deserialize, Serialize};

/// How much of the screen the page has that power comes on with, until the crew goes on from
/// it, as whoever installs the display chooses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartupExtent {
    /// All of it.
    #[default]
    Whole,
    /// The half where a page stands. The engine strip, the flight instruments and the alerts
    /// are in use beside it.
    Half,
}
