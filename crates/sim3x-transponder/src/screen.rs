//! What the unit's own screen shows, as values.

use sim3x_lines::{Code, FlightId, TransponderMode};

/// What the screen shows. A dark one shows nothing at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    /// The mode.
    pub mode: TransponderMode,
    /// The figures in the place of the code.
    pub figures: Figures,
    /// The word of the identification pulse stands there, for as long as it is sent.
    pub is_identifying: bool,
    /// The sign of an answer is lit.
    pub has_replied: bool,
    /// The flight identification, on the page at the right. It is the only page the unit has.
    pub flight_id: FlightId,
}

/// The large figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figures {
    /// The code in use.
    InUse(Code),
    /// A code that is being entered. A place that is not filled yet is an underscored blank
    /// (XCD-004).
    Entry([Option<u8>; 4]),
}
