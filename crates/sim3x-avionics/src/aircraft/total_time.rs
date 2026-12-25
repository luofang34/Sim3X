//! What tells the engine monitor that the aircraft is in use.

use serde::{Deserialize, Serialize};

/// While what holds the total time of the aircraft runs, as whoever installs the display
/// chooses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TotalTime {
    /// It is not recorded.
    None,
    /// While the engine has oil pressure.
    #[default]
    OilPressure,
    /// While the aircraft is in the air.
    InFlight,
    /// While the engine runs.
    EngineRunning,
}
