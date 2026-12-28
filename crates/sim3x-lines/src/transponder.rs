//! What the transponder and the display tell each other.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::{FlightId, PressureAltitude, Refused, Seconds};

/// A code: four digits from 0 to 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Code(u16);

impl Code {
    /// The code for flight under visual rules in the United States, 1200.
    pub const VISUAL: Self = Self(0o1200);

    /// The code `number`, of which each digit is three bits, the first one highest.
    ///
    /// # Errors
    ///
    /// Returns [`Refused::CodeOutOfRange`] for a number of more than four octal digits.
    pub const fn new(number: u16) -> Result<Self, Refused> {
        if number <= 0o7777 {
            Ok(Self(number))
        } else {
            Err(Refused::CodeOutOfRange)
        }
    }

    /// The code with these digits, the first one first.
    ///
    /// # Errors
    ///
    /// Returns [`Refused::CodeOutOfRange`] if one of them is above 7.
    pub fn from_digits(digits: [u8; 4]) -> Result<Self, Refused> {
        digits
            .into_iter()
            .try_fold(0, |number, digit| {
                (digit <= 7).then(|| number << 3 | u16::from(digit))
            })
            .map(Self)
            .ok_or(Refused::CodeOutOfRange)
    }

    /// The number of which each digit is three bits.
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Its digits, the first one first.
    pub fn digits(self) -> [u8; 4] {
        [9, 6, 3, 0].map(|bits| (self.0 >> bits & 7) as u8)
    }
}

/// The mode the crew chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransponderMode {
    /// Powered and silent, on the ground and in the air.
    Standby,
    /// Replies without altitude.
    On,
    /// Replies with pressure altitude in the air, and to surface radar on the ground.
    Altitude,
}

/// What the transponder finds wrong with itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransponderFault {
    /// It reports a fault.
    Failed,
    /// It is not configured for this aircraft.
    Misconfigured,
}

/// What the transponder tells the display of itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransponderState {
    /// The code.
    pub code: Code,
    /// The mode.
    pub mode: TransponderMode,
    /// The sign of a reply is lit. The transponder itself keeps the time for which it is.
    pub replied: bool,
    /// How long the identification pulse goes on. Zero when none is sent.
    pub ident_left: Seconds,
    /// What is wrong with it.
    pub fault: Option<TransponderFault>,
    /// It cannot broadcast positions, whether the crew lets it or not. Without a fault it still
    /// answers. That there is no position to broadcast is not meant.
    pub broadcast_failed: bool,
    /// The flight identification.
    pub flight_id: FlightId,
    /// The crew lets positions be broadcast. Whether there is one to broadcast is not said.
    pub broadcasts: bool,
}

/// What the transponder is told all the time by the way its commands come.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToTransponder {
    /// The pressure altitude, while it is measured.
    pub pressure_altitude: Option<PressureAltitude>,
}
