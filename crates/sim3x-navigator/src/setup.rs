//! What an installer sets, and what the maker has written into the unit.

use crate::fuel::FuelDensity;

/// Units that can be connected at most.
pub const CONNECTED: usize = 8;

/// The setup of the unit. It is part of the unit and outlasts its supply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setup {
    /// What the maker has written into it.
    pub product: Product,
    /// A heading is wired to it.
    pub has_heading: bool,
    /// A pressure altitude is wired to it.
    pub has_pressure_altitude: bool,
    /// It has the key that changes the source of the course indicator. Without it another unit does
    /// that (190-01004-03 Rev. P, sec. 8.4).
    pub has_course_key: bool,
    /// Whether a new unit flies the plans that the display in the same panel shares. None where no
    /// such display is connected (190-01004-03 Rev. P, sec. 15.4.6.3).
    pub takes_plans: Option<bool>,
    /// The configured COM sidetone volume, percent (0 to 100), where an installer has enabled
    /// sidetone control. None where it is not enabled (190-01004-03 Rev. P, sec. 15.4.4.3).
    pub sidetone: Option<u8>,
    /// The names of the units that are connected.
    pub connected: [Option<&'static str>; CONNECTED],
    /// The weight of the fuel.
    pub fuel_density: FuelDensity,
    /// Faster than this over the ground the aircraft counts as in the air, knots.
    pub in_air_kt: f64,
}

/// The setup as it is taken where nobody knows it: that heading and altitude come over the
/// display is assumed, and so is the key for the source, which the figures have. Its crew has to
/// switch on that it takes the plans of that display.
impl Default for Setup {
    fn default() -> Self {
        Self {
            product: Product::default(),
            has_heading: true,
            has_pressure_altitude: true,
            has_course_key: true,
            takes_plans: Some(false),
            sidetone: None,
            connected: [None; CONNECTED],
            fuel_density: FuelDensity::GASOLINE,
            // The example of 190-01004-03 Rev. P, sec. 14.2.
            in_air_kt: 30.0,
        }
    }
}

/// What the maker has written into the unit. Whoever installs it fills this in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Product {
    /// Its name in the start picture.
    pub name: &'static str,
    /// The short name by which its messages call it.
    pub short_name: &'static str,
    /// The line of the copyright.
    pub copyright: &'static str,
    /// The version of its software.
    pub software: &'static str,
    /// The version of the software of its receiver for satellites.
    pub receiver_software: &'static str,
    /// Its serial number.
    pub serial: &'static str,
    /// The identification of the system.
    pub system: &'static str,
    /// The names of its other parts, each with the version of its software.
    pub parts: &'static [(&'static str, &'static str)],
}
