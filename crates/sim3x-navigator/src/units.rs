//! The units in which the unit shows its values (NSY-037).

use serde::{Deserialize, Serialize};

use crate::choices::choices;
use crate::fuel::FuelUnit;

choices!(
    /// Heights and vertical speeds.
    AltitudeUnit {
        /// Feet, and feet in a minute.
        Feet => "Feet (FT/FPM)",
        /// Metres, and metres in a second.
        Metres => "Meters (M/MPS)",
    }
);
choices!(
    /// Distances and speeds.
    DistanceUnit {
        /// Nautical miles and knots.
        Nautical => "Nautical Miles (NM/KT)",
        /// Kilometres, and kilometres in an hour.
        Kilometres => "Kilometers (KM/KPH)",
        /// Statute miles, and those in an hour.
        Statute => "Statute Miles (SM/MPH)",
    }
);
choices!(
    /// What angles are counted from (NSY-039).
    NavAngle {
        /// Magnetic north.
        Magnetic => "Magnetic (\u{b0})",
        /// True north.
        True => "True (\u{b0}T)",
        /// The variation that the crew has set.
        User => "User (\u{b0}u)",
    }
);
choices!(
    /// How a position is written (NSY-041), in the order of sec. 15.7.3.
    PositionFormat {
        /// Degrees with decimals.
        Degrees => "LAT/LON DD.D\u{b0}",
        /// Degrees and minutes with decimals.
        Minutes => "LAT/LON DD\u{b0}MM.M'",
        /// Degrees, minutes and seconds.
        Seconds => "LAT/LON DD\u{b0}MM'SS\"",
        /// The British grid.
        British => "British National Grid",
        /// The Irish grid.
        Irish => "Irish National Grid",
        /// The Swiss grid.
        Swiss => "Swiss National Grid",
        /// The military grid.
        Mgrs => "MGRS",
        /// The universal grid.
        Utm => "UTM",
    }
);
choices!(
    /// Pressures.
    PressureUnit {
        /// Inches of mercury.
        Inches => "Inches of Mercury (IN)",
        /// Hectopascals.
        Hectopascals => "Hectopascals (HPA)",
        /// Millibars.
        Millibars => "Millibars (MB)",
    }
);
choices!(
    /// Temperatures.
    TemperatureUnit {
        /// Celsius.
        Celsius => "Celsius (\u{b0}C)",
        /// Fahrenheit.
        Fahrenheit => "Fahrenheit (\u{b0}F)",
    }
);

impl AltitudeUnit {
    /// What a foot is in it.
    pub const fn of_a_foot(self) -> f64 {
        match self {
            Self::Feet => 1.0,
            Self::Metres => 0.3048,
        }
    }

    /// The same of the vertical speeds: metres go with seconds.
    pub const fn of_a_foot_in_a_minute(self) -> f64 {
        match self {
            Self::Feet => 1.0,
            Self::Metres => 0.3048 / 60.0,
        }
    }
}

impl DistanceUnit {
    /// What a nautical mile is in it, or a knot in that for speeds.
    pub const fn of_a_mile(self) -> f64 {
        match self {
            Self::Nautical => 1.0,
            Self::Kilometres => 1.852,
            Self::Statute => 1.852 / 1.609_344,
        }
    }
}

impl PressureUnit {
    /// What an inch of mercury is in it.
    pub const fn of_an_inch(self) -> f64 {
        match self {
            Self::Inches => 1.0,
            Self::Hectopascals | Self::Millibars => 33.863_89,
        }
    }
}

impl TemperatureUnit {
    /// Degrees Celsius in it.
    pub const fn of_celsius(self, celsius: f64) -> f64 {
        match self {
            Self::Celsius => celsius,
            Self::Fahrenheit => celsius * 1.8 + 32.0,
        }
    }

    /// Its degrees in Celsius.
    pub(crate) const fn to_celsius(self, degrees: f64) -> f64 {
        match self {
            Self::Celsius => degrees,
            Self::Fahrenheit => (degrees - 32.0) / 1.8,
        }
    }
}

/// Every unit that can be chosen. Which hold before anybody has chosen is assumed: those of
/// the figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Units {
    /// Heights and vertical speeds.
    pub altitude: AltitudeUnit,
    /// Distances and speeds.
    pub distance: DistanceUnit,
    /// Fuel (NSY-038).
    pub fuel: FuelUnit,
    /// Angles.
    pub angle: NavAngle,
    /// The variation of the crew, whole degrees, east positive, up to 179.
    pub variation: i16,
    /// Positions.
    pub position: PositionFormat,
    /// Pressures.
    pub pressure: PressureUnit,
    /// Temperatures.
    pub temperature: TemperatureUnit,
}

impl Default for Units {
    fn default() -> Self {
        Self {
            altitude: AltitudeUnit::Feet,
            distance: DistanceUnit::Nautical,
            fuel: FuelUnit::Gallons,
            angle: NavAngle::Magnetic,
            variation: 0,
            position: PositionFormat::Minutes,
            pressure: PressureUnit::Inches,
            temperature: TemperatureUnit::Celsius,
        }
    }
}

impl PositionFormat {
    /// The grids are not built yet: a position is then written in latitude and longitude.
    pub(crate) const fn is_built(self) -> bool {
        matches!(self, Self::Minutes | Self::Degrees | Self::Seconds)
    }
}
