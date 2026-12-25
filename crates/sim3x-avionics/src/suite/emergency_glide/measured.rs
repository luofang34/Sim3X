//! How the aircraft really glides.

use serde::{Deserialize, Serialize};

use crate::earth::FEET_PER_NM;
use crate::suite::flight::blend;

/// Time constant of the average, seconds. A change of flaps is taken up to 95 in a hundred
/// within three of them, the thirty seconds the guide allows.
const TAU_S: f64 = 10.0;
/// Slower than this through the air nothing is measured, knots.
const SLOWEST_KT: f64 = 30.0;
/// The flattest and the steepest glide told apart from others: an aircraft that does not sink
/// would come any distance.
const FLATTEST: f64 = 1.0 / 60.0;
const STEEPEST: f64 = 1.0;
/// Standard gravity, feet per second squared.
const G_FT_S2: f64 = 32.174;
/// Feet per second in a knot.
const FT_S_PER_KT: f64 = FEET_PER_NM / 3_600.0;

/// The glide as it has been of late.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) struct Measured {
    /// Height given up for each length flown through the air.
    steepness: f64,
}

impl Measured {
    /// Nothing is measured yet: the aircraft is taken to glide at its configured `ratio`.
    pub(super) fn from(ratio: f64) -> Self {
        Self {
            steepness: 1.0 / ratio,
        }
    }

    pub(super) fn ratio(&self) -> f64 {
        1.0 / self.steepness.clamp(FLATTEST, STEEPEST)
    }

    /// Takes in how the aircraft moves now. Speed given up counts like height: an aircraft
    /// that slows down to its best speed holds its height for a while and glides no better.
    pub(super) fn step(&mut self, tas_kt: f64, accel_kt_s: f64, vs_fpm: f64, dt_s: f64) {
        if tas_kt < SLOWEST_KT {
            return;
        }
        let sinks = -vs_fpm / 60.0 / (tas_kt * FT_S_PER_KT);
        let slows = -accel_kt_s * FT_S_PER_KT / G_FT_S2;
        let now = (sinks + slows).clamp(-STEEPEST, STEEPEST);
        self.steepness += (now - self.steepness) * blend(dt_s, TAU_S);
    }
}
