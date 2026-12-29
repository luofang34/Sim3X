//! What follows from what is measured in the air, by the standard atmosphere.

use libm::{atan2, cos, hypot, pow, sin, sqrt};

/// The temperature of the standard atmosphere at sea level, and that of zero Celsius, kelvin.
const SEA_LEVEL_K: f64 = 288.15;
const ZERO_C_K: f64 = 273.15;
/// The speed of sound at a kelvin, and at that sea level, knots.
const SOUND_KT: f64 = 38.967_85;
const SEA_LEVEL_SOUND_KT: f64 = 661.479;
/// The setting of an altimeter that shows the pressure altitude, inches of mercury.
const STANDARD_INHG: f64 = 29.92;

/// The pressure altitude where an altimeter with this setting shows `indicated_ft`, feet.
pub(super) fn pressure_altitude_ft(indicated_ft: f64, inhg: f64) -> f64 {
    indicated_ft - 145_366.45 * (1.0 - pow(STANDARD_INHG / inhg, 0.190_284))
}

/// The pressure at a pressure altitude, as a share of that at sea level.
fn pressure(altitude_ft: f64) -> f64 {
    pow((1.0 - 6.875_59e-6 * altitude_ft).max(0.05), 5.255_88)
}

/// Air through which an aircraft flies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Flown {
    /// How fast it goes through it, knots.
    pub(super) true_kt: f64,
    /// The altitude at which the standard atmosphere is as dense, feet.
    pub(super) density_ft: f64,
}

impl Flown {
    /// At a pressure altitude with a calibrated airspeed, where a probe that stops the air measures
    /// `total_c`.
    pub(super) fn of(altitude_ft: f64, calibrated_kt: f64, total_c: f64) -> Self {
        let pressure = pressure(altitude_ft);
        // The pressure that the airspeed adds at sea level, and here to the pressure of here.
        let fast = calibrated_kt / SEA_LEVEL_SOUND_KT;
        let added = pow(1.0 + 0.2 * fast * fast, 3.5) - 1.0;
        // The share by which the air that is stopped is warmer.
        let warmer = pow(added / pressure + 1.0, 2.0 / 7.0);
        let still_k = (total_c + ZERO_C_K).max(1.0) / warmer;
        let density = pressure * SEA_LEVEL_K / still_k;
        Self {
            true_kt: sqrt(5.0 * (warmer - 1.0)) * SOUND_KT * sqrt(still_k),
            density_ft: 145_442.16 * (1.0 - pow(density, 0.234_969)),
        }
    }
}

/// Where the wind comes from, degrees up to 360, and how strong it is, knots. It is what an
/// aircraft moves over the `ground` and not `through` the air. Both have a direction in degrees and
/// knots.
pub(crate) fn wind(ground: (f64, f64), through: (f64, f64)) -> (f64, f64) {
    let [north, east] = [cos, sin].map(|part: fn(f64) -> f64| {
        let of = |(deg, knots): (f64, f64)| knots * part(deg.to_radians());
        of(ground) - of(through)
    });
    let from = atan2(east, north).to_degrees() + 180.0;
    (from, hypot(north, east))
}
