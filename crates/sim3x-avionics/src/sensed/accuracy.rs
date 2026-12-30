//! How well a position is known by the satellites that it is worked out from, for hosts whose
//! simulator does not tell it.

#[cfg(test)]
mod tests;

use libm::{cos, sin, sqrt};

use super::{Satellite, Sensed};

/// Satellites a position with a height is worked out from.
const FOR_HEIGHT: usize = 4;
/// The error of a position, feet, where the satellites stand so that its dilution is one. It
/// is chosen and not measured, since nothing told it.
const CORRECTED_FT: f64 = 12.0;
/// The same without the wide-area corrections.
const UNCORRECTED_FT: f64 = 32.0;
/// Satellites that stand almost in one plane give no position.
const LEAST_SPREAD: f64 = 1e-6;

impl Sensed {
    /// Estimates how well the positions are known, by where the satellites in use stand. With
    /// too few of them for that the accuracy stays as the host gave it.
    ///
    /// It is an estimate, as that of a receiver is, and not the error that the position has.
    #[must_use]
    pub fn with_estimated_accuracy(mut self) -> Self {
        if let Some(dilution) = horizontal_dilution(self.satellites.iter()) {
            for fix in self.gps.iter_mut().chain(&mut self.navigator.fix) {
                let range_ft = if fix.augmented {
                    CORRECTED_FT
                } else {
                    UNCORRECTED_FT
                };
                fix.accuracy_ft = range_ft * dilution;
            }
        }
        self
    }
}

/// How many times the error of a distance to a satellite is in the position over the ground,
/// for a receiver that finds the time from the same satellites. None where those of `satellites`
/// on which it rests are too few for a height, or stand too close to one plane.
#[must_use]
pub fn horizontal_dilution<'a>(
    satellites: impl Iterator<Item = &'a Satellite> + Clone,
) -> Option<f64> {
    let used = || {
        satellites
            .clone()
            .filter(|seen| seen.gives_distance())
            .map(toward)
    };
    let count = used().count();
    if count < FOR_HEIGHT {
        return None;
    }
    let add = |[a, b, c]: [f64; 3], [x, y, z]: [f64; 3]| [a + x, b + y, c + z];
    // An error of the clock lengthens all distances alike, so only what differs from the
    // middle of the directions tells the place.
    let [east, north, up] = used().fold([0.0; 3], add).map(|sum| sum / count as f64);
    let apart = || used().map(move |[e, n, u]| [e - east, n - north, u - up]);
    let [ee, nn, uu] = apart()
        .map(|[e, n, u]| [e * e, n * n, u * u])
        .fold([0.0; 3], add);
    let [en, eu, nu] = apart()
        .map(|[e, n, u]| [e * n, e * u, n * u])
        .fold([0.0; 3], add);
    // The first two of the diagonal of the inverse of the matrix of these sums.
    let (of_east, of_north) = (nn * uu - nu * nu, ee * uu - eu * eu);
    let spread = ee * of_east - en * (en * uu - nu * eu) + eu * (en * nu - nn * eu);
    (spread > LEAST_SPREAD).then(|| sqrt((of_east + of_north) / spread))
}

/// The direction to a satellite: east, north and up.
fn toward(seen: &Satellite) -> [f64; 3] {
    let elevation = f64::from(seen.elevation_deg).to_radians();
    let azimuth = f64::from(seen.azimuth_deg).to_radians();
    let level = cos(elevation);
    [level * sin(azimuth), level * cos(azimuth), sin(elevation)]
}
