//! What the unit has to say of its installation (190-01499-00 Rev. H, sec. 7.2).

/// A message. Of those in table 7-1 these are the ones of which the unit can see the cause: the
/// others speak of faults inside it or of units that it is not connected to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// It has too little to go by to warn of traffic.
    TrafficAlerting,
    /// It gets no position to broadcast.
    PositionInput,
    /// It gets no pressure altitude.
    PressureAltitude,
}

impl Message {
    /// All of them, in the order of the table.
    pub const ALL: [Self; 3] = [
        Self::TrafficAlerting,
        Self::PositionInput,
        Self::PressureAltitude,
    ];
}
