//! What the unit has to say of itself (sec. 1.6).

/// A message. Of those in table 1-2 these are the ones of which the unit can see the cause: the
/// others speak of faults inside it, or of parts that it does not have here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// The bus does not feed it.
    ExternalPowerLost,
    /// Its battery has little charge.
    LowBattery,
    /// The line from the navigator is dead.
    NoNavigator,
}

impl Message {
    /// All of them, in the order of the table.
    pub const ALL: [Self; 3] = [Self::ExternalPowerLost, Self::LowBattery, Self::NoNavigator];
}
