//! What stands on its screen.

use avionics_base::readings::AltimeterSetting;

use crate::{Attitude, BatteryView, Ground, Heading, REFERENCES, Reference, Speeds};

/// What it shows of the attitude (sec. 1.4.1.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Horizon {
    /// It has none yet, and the wings are to be kept level.
    Levelling,
    /// One that can be used, though it is not yet within its limits.
    Settling(Attitude),
    /// One within its limits.
    Steady(Attitude),
    /// The sensors for it have failed.
    Failed,
}

impl Horizon {
    /// The attitude, if there is one to fly by.
    #[must_use]
    pub const fn attitude(self) -> Option<Attitude> {
        match self {
            Self::Settling(attitude) | Self::Steady(attitude) => Some(attitude),
            Self::Levelling | Self::Failed => None,
        }
    }
}

/// What it shows of the air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirView {
    /// Indicated airspeed, knots.
    pub ias_kt: f64,
    /// How much more that will be in six seconds, knots.
    pub trend_kt: f64,
    /// The altitude at its own altimeter setting, feet.
    pub altitude_ft: f64,
    /// Vertical speed, feet a minute.
    pub vertical_fpm: f64,
}

/// What stands on its screen while it is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The attitude.
    pub horizon: Horizon,
    /// The magnetic heading.
    pub heading: Option<Heading>,
    /// Airspeed and altitude.
    pub air: Option<AirView>,
    /// The motion over the ground.
    pub ground: Option<Ground>,
    /// What its altimeter is set to.
    pub setting: AltimeterSetting,
    /// The battery, while that is to be seen.
    pub battery: Option<BatteryView>,
    /// The speeds of the aircraft, for the colours of the strip.
    pub speeds: Option<Speeds>,
    /// The speed references.
    pub references: [Option<Reference>; REFERENCES],
}
