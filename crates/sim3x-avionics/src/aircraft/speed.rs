//! The unit an aircraft's airspeeds are read in.

use libm::round;
use serde::{Deserialize, Serialize};

/// The unit indicated airspeeds are read in, that of the aircraft's handbook. Speeds are kept
/// in knots whatever it is; the true airspeed and the ground speed are shown in knots too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SpeedUnit {
    /// Knots.
    #[default]
    Knots,
    /// Statute miles per hour.
    MilesPerHour,
    /// Kilometres per hour.
    KilometresPerHour,
}

impl SpeedUnit {
    /// How many of it make a knot.
    const fn in_a_knot(self) -> f64 {
        match self {
            Self::Knots => 1.0,
            Self::MilesPerHour => 1_852.0 / 1_609.344,
            Self::KilometresPerHour => 1.852,
        }
    }

    /// `kt` in this unit.
    #[must_use]
    pub const fn of_kt(self, kt: f64) -> f64 {
        kt * self.in_a_knot()
    }

    /// `value` of this unit in knots.
    #[must_use]
    pub const fn to_kt(self, value: f64) -> f64 {
        value / self.in_a_knot()
    }

    /// The whole number of this unit nearest to `kt`, and `steps` more, in knots.
    #[must_use]
    pub fn stepped_kt(self, kt: f64, steps: f64) -> f64 {
        self.to_kt(round(self.of_kt(kt)) + steps)
    }

    /// Its letters beside a figure.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Knots => "KT",
            Self::MilesPerHour => "MPH",
            Self::KilometresPerHour => "KPH",
        }
    }
}
