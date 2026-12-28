//! The two radios of the unit and what they are tuned to.

use core::fmt;

use serde::{Deserialize, Serialize};
use sim3x_lines::{ComChannel, ComSpacing, NavChannel};

/// The highest name of a channel for speech, kilohertz. The wide ones end at 136.975 (NCM-001);
/// that the narrow ones beside it are there too is assumed.
const COM_LAST_KHZ: u32 = 136_990;
/// The wide channels for speech lie so far apart, kilohertz.
const WIDE_KHZ: u32 = 25;

/// One of the two radios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Side {
    /// The radio for speech.
    #[default]
    Com,
    /// The receiver for navigation.
    Nav,
}

impl Side {
    /// The one that is not this.
    pub const fn other(self) -> Self {
        match self {
            Self::Com => Self::Nav,
            Self::Nav => Self::Com,
        }
    }

    /// The first kilohertz of its band, and the last.
    pub(crate) const fn band(self) -> [u32; 2] {
        match self {
            Self::Com => [118_000, COM_LAST_KHZ],
            Self::Nav => [108_000, 117_950],
        }
    }
}

/// A frequency of one of the radios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Frequency {
    /// For speech.
    Com(ComChannel),
    /// For navigation.
    Nav(NavChannel),
}

impl Frequency {
    /// The radio it belongs to.
    pub const fn side(self) -> Side {
        match self {
            Self::Com(_) => Side::Com,
            Self::Nav(_) => Side::Nav,
        }
    }

    /// Its name, kilohertz.
    pub const fn khz(self) -> u32 {
        match self {
            Self::Com(channel) => channel.khz(),
            Self::Nav(channel) => channel.khz(),
        }
    }

    /// The channel `khz` of `side`, if a radio with this `spacing` can be tuned to it
    /// (NCM-001, NCM-002, NNV-001).
    pub(crate) fn tunable(side: Side, khz: u32, spacing: ComSpacing) -> Option<Self> {
        let frequency = match side {
            Side::Com => Self::Com(ComChannel::new(khz).ok()?),
            Side::Nav => Self::Nav(NavChannel::new(khz).ok()?),
        };
        frequency.is_tunable(spacing).then_some(frequency)
    }

    pub(crate) const fn is_tunable(self, spacing: ComSpacing) -> bool {
        match self {
            Self::Com(channel) => {
                let is_wide = channel.khz().is_multiple_of(WIDE_KHZ);
                is_wide || matches!(spacing, ComSpacing::Narrow)
            }
            Self::Nav(_) => true,
        }
    }

    /// It as it is written on the screen: with two decimals, and with three where the narrow
    /// channels are in use, which is assumed.
    pub const fn written(self, spacing: ComSpacing) -> Written {
        Written {
            khz: self.khz(),
            has_three: matches!((self, spacing), (Self::Com(_), ComSpacing::Narrow)),
        }
    }
}

/// A frequency in megahertz with its decimals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    khz: u32,
    has_three: bool,
}

/// The third decimal is left out, not rounded: 136.075 is `136.07`.
impl fmt::Display for Written {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [mhz, part] = [self.khz / 1_000, self.khz % 1_000];
        if self.has_three {
            write!(f, "{mhz}.{part:03}")
        } else {
            write!(f, "{mhz}.{:02}", part / 10)
        }
    }
}
