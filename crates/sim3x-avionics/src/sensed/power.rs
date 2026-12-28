//! Whether the aircraft has power for the avionics, for whoever installs them in one.

#[cfg(test)]
mod tests;

/// Below this nothing aboard works, volts. Units made for aircraft of 14 and of 28 volts work
/// down to about here, and a battery that turns a starter stays above it. A battery that is
/// merely weak is for the crew, whom the avionics warn long before.
pub const LEAST_VOLTS: f64 = 9.0;
/// The avionics live through a gap as short as this on what they have stored, seconds: a bus
/// that changes from one source to another is no reason to start them again. The servos and
/// the trim motor store nothing.
pub const RIDES_THROUGH_S: f64 = 0.5;

/// What the bus gives in one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Supply {
    /// Enough for everything.
    Works,
    /// Too little for the servos. The avionics still live.
    Dips,
    /// Too little for anything, for too long.
    Fails,
    /// Enough again, after the avionics went off.
    Returns,
}

/// The power of the avionics.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Power {
    /// Nobody has told of it yet.
    #[default]
    Unknown,
    /// The bus gave enough last time.
    On,
    /// It has given too little for so many seconds.
    Low(f64),
    /// The avionics are off.
    Off,
}

impl Power {
    /// Whether the avionics live.
    #[must_use]
    pub const fn is_on(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// Follows the bus, which has these `volts` now, `dt_s` after the last time. An aircraft
    /// that tells of none is taken to have power.
    pub fn follow(&mut self, volts: Option<f64>, dt_s: f64) -> Supply {
        let enough = volts.is_none_or(|volts| volts >= LEAST_VOLTS);
        let (next, supply) = match *self {
            Self::Off if enough => (Self::On, Supply::Returns),
            _ if enough => (Self::On, Supply::Works),
            // They were never on: a flight that begins with the battery off.
            Self::Unknown | Self::Off => (Self::Off, Supply::Fails),
            Self::On => (Self::Low(0.0), Supply::Dips),
            Self::Low(for_s) if for_s + dt_s < RIDES_THROUGH_S => {
                (Self::Low(for_s + dt_s), Supply::Dips)
            }
            Self::Low(_) => (Self::Off, Supply::Fails),
        };
        *self = next;
        supply
    }
}
