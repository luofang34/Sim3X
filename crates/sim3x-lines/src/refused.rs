//! Why something was not done.

use core::error::Error;
use core::fmt;

/// Why a unit did not do what it was asked, or why a value cannot be made. A unit that has
/// refused a request has changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refused {
    /// There is no such radio.
    NoSuchRadio,
    /// Nothing is heard from the unit that would have to do it.
    UnitSilent,
    /// The unit is heard, but has failed and cannot do it.
    UnitFailed,
    /// The radio does not cover the frequency, or it is not one of its channels.
    FrequencyOutOfRange,
    /// The code is not four digits from 0 to 7.
    CodeOutOfRange,
    /// The value is not one that can exist or be set.
    ValueOutOfRange,
    /// The key does nothing in the state the unit is in, as identifying does in standby.
    KeyInhibited,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoSuchRadio => "there is no such radio",
            Self::UnitSilent => "nothing is heard from the unit",
            Self::UnitFailed => "the unit has failed",
            Self::FrequencyOutOfRange => "the frequency is no channel of the radio",
            Self::CodeOutOfRange => "the code is not four digits from 0 to 7",
            Self::ValueOutOfRange => "there is no such value",
            Self::KeyInhibited => "the key does nothing now",
        })
    }
}

impl Error for Refused {}
