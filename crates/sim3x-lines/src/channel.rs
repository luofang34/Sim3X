//! The channels of the radios.

#[cfg(test)]
mod tests;

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::Refused;

/// A channel for speech, 118.000 to 136.990 MHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct ComChannel(u32);

impl ComChannel {
    /// The channel with the name `khz`, kilohertz.
    ///
    /// The narrow channels, a third of 25 kHz wide, are named in steps of 5 kHz. The names
    /// that end in 20, 45, 70 and 95 belong to none.
    ///
    /// # Errors
    ///
    /// Returns [`Refused::FrequencyOutOfRange`] for a number that is no channel's name.
    pub const fn new(khz: u32) -> Result<Self, Refused> {
        let is_name = khz.is_multiple_of(5) && !matches!(khz % 100, 20 | 45 | 70 | 95);
        if khz >= 118_000 && khz <= 136_990 && is_name {
            Ok(Self(khz))
        } else {
            Err(Refused::FrequencyOutOfRange)
        }
    }

    /// Its name, kilohertz.
    pub const fn khz(self) -> u32 {
        self.0
    }
}

/// Writes it in megahertz with three decimals: `118.100`.
impl fmt::Display for ComChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:03}", self.0 / 1_000, self.0 % 1_000)
    }
}

/// A channel for navigation, 108.00 to 117.95 MHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct NavChannel(u32);

impl NavChannel {
    /// The channel on `khz`, kilohertz. They are 50 kHz apart.
    ///
    /// # Errors
    ///
    /// Returns [`Refused::FrequencyOutOfRange`] for a frequency on which there is none.
    pub const fn new(khz: u32) -> Result<Self, Refused> {
        if khz >= 108_000 && khz <= 117_950 && khz.is_multiple_of(50) {
            Ok(Self(khz))
        } else {
            Err(Refused::FrequencyOutOfRange)
        }
    }

    /// Its frequency, kilohertz.
    pub const fn khz(self) -> u32 {
        self.0
    }
}

/// Writes it in megahertz with two decimals: `110.30`.
impl fmt::Display for NavChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:02}", self.0 / 1_000, self.0 % 1_000 / 10)
    }
}
