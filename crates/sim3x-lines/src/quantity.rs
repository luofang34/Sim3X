//! Quantities that are always numbers within their range.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::Refused;

macro_rules! quantity {
    ($(#[$doc:meta])* $name:ident, $range:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        pub struct $name(f64);

        impl $name {
            /// This quantity, kept exactly as it is given.
            ///
            /// # Errors
            ///
            /// Returns [`Refused::ValueOutOfRange`] beyond the range, and for what is no
            /// finite number.
            pub fn new(value: f64) -> Result<Self, Refused> {
                if ($range).contains(&value) {
                    Ok(Self(value))
                } else {
                    Err(Refused::ValueOutOfRange)
                }
            }

            /// The number, in the unit of this quantity.
            pub const fn get(self) -> f64 {
                self.0
            }
        }
    };
}

quantity!(
    /// A course, a track or a radial, degrees from 0 to 360. Both ends are north, but not the
    /// same value.
    Direction,
    0.0..=360.0
);
quantity!(
    /// How far something lies to the right, degrees from -180 to 180.
    Offset,
    -180.0..=180.0
);
quantity!(
    /// How far the glide slope lies above the aircraft, degrees. Any finite number is one, as
    /// a receiver tells it by its needle and not by an angle that was measured.
    SlopeOffset,
    f64::MIN..=f64::MAX
);
quantity!(
    /// A distance, nautical miles from zero.
    Miles,
    0.0..=f64::MAX
);
quantity!(
    /// A time, seconds from zero.
    Seconds,
    0.0..=f64::MAX
);
quantity!(
    /// An altitude at 1013.25 hPa, feet from -2,000 to 100,000.
    PressureAltitude,
    -2_000.0..=100_000.0
);
quantity!(
    /// A height above mean sea level by satellite, feet from -2,000 to 200,000.
    Height,
    -2_000.0..=200_000.0
);
quantity!(
    /// A speed over the ground, knots from 0 to 2,000.
    GroundSpeed,
    0.0..=2_000.0
);
quantity!(
    /// The estimated horizontal error of a position, feet from zero.
    Accuracy,
    0.0..=f64::MAX
);
quantity!(
    /// A latitude, degrees north from -90 to 90.
    Latitude,
    -90.0..=90.0
);
quantity!(
    /// A longitude, degrees east from -180 to 180.
    Longitude,
    -180.0..=180.0
);

impl Seconds {
    /// No time at all.
    pub const ZERO: Self = Self(0.0);
}

/// A volume, from zero to one.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Volume(f32);

impl Volume {
    /// The volume `share`. Beyond an end of the control it is that end.
    ///
    /// # Errors
    ///
    /// Returns [`Refused::ValueOutOfRange`] for what is no finite number.
    pub fn new(share: f32) -> Result<Self, Refused> {
        if share.is_finite() {
            Ok(Self(share.clamp(0.0, 1.0)))
        } else {
            Err(Refused::ValueOutOfRange)
        }
    }

    /// The share of the full volume.
    pub const fn get(self) -> f32 {
        self.0
    }
}
