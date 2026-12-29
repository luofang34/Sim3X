//! Whether satellites that stand in some directions can check each other (sec. 14.3).
//!
//! An error in the distance to one of them moves the place, and it shows in what the distances
//! tell against each other. How much it does of either depends on the directions alone. The
//! satellite whose error moves the place farthest for what it shows decides: the place is
//! protected as far as the least error of that satellite moves it which is found.
//!
//! That fewer than five satellites cannot do it, and how well the place has to be protected, is in
//! 190-02046-01 Rev. A, appendix D. The method of the unit, how sure it wants to be and the error
//! with which it reckons no document at hand tells. They are assumed, and stand here alone.

use libm::{cos, sin, sqrt};

/// How far a distance to a satellite is off without corrections, metres, one standard deviation.
const RANGE_ERROR_M: f64 = 12.0;
/// The least error that is found in all but one of 1,000 cases, by a test that is wrong in one of
/// 15,000: in so many deviations of a distance, for one satellite and more beyond the four that a
/// place needs.
pub(crate) const LEAST_FOUND: [f64; 11] = [
    7.0781, 7.3883, 7.6091, 7.7880, 7.9413, 8.0769, 8.1994, 8.3116, 8.4154, 8.5124, 8.6035,
];
/// How well the place has to be protected on an approach that has no vertical guidance, nautical
/// miles.
const APPROACH_NM: f64 = 0.3;
/// Fewer cannot check each other.
const LEAST_SATELLITES: usize = 5;
const METRES_IN_A_MILE: f64 = 1_852.0;
/// A smaller number is what is left of nothing after the arithmetic.
const NOTHING: f64 = 1e-9;

/// Where a satellite stands for somebody who looks for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sight {
    /// The true direction, degrees.
    pub azimuth_deg: f32,
    /// How high, degrees above the horizon.
    pub elevation_deg: f32,
}

impl Sight {
    /// The way to it: east, north and up.
    fn toward(self) -> [f64; 3] {
        let [azimuth, elevation] =
            [self.azimuth_deg, self.elevation_deg].map(|angle| f64::from(angle).to_radians());
        let level = cos(elevation);
        [level * sin(azimuth), level * cos(azimuth), sin(elevation)]
    }
}

/// Whether those that are `seen` check each other well enough for an approach.
pub(crate) fn is_enough(seen: impl Iterator<Item = Sight> + Clone) -> bool {
    protected_nm(seen).is_some_and(|radius_nm| radius_nm <= APPROACH_NM)
}

/// How far from the place that is worked out the true one can be before it is found, nautical
/// miles. None if an error of one of them is never found.
pub(crate) fn protected_nm(seen: impl Iterator<Item = Sight> + Clone) -> Option<f64> {
    let count = seen.clone().count();
    let least_found = LEAST_FOUND.get(count.checked_sub(LEAST_SATELLITES)?)?;
    let ways = seen.map(Sight::toward);
    let add = |[a, b, c]: [f64; 3], [x, y, z]: [f64; 3]| [a + x, b + y, c + z];
    // An error of the clock lengthens all distances alike, so only what differs from the middle of
    // the ways tells the place.
    let [east, north, up] = ways
        .clone()
        .fold([0.0; 3], add)
        .map(|sum| sum / count as f64);
    let apart = ways.map(|[e, n, u]| [e - east, n - north, u - up]);
    let share = Shares::of(apart.clone())?;
    let mut steepest = 0.0_f64;
    for way in apart {
        let [moved_east, moved_north, raised] = share.of_error(way);
        let moves = sqrt(moved_east * moved_east + moved_north * moved_north);
        let [e, n, u] = way;
        let hidden = 1.0 / count as f64 + moved_east * e + moved_north * n + raised * u;
        if moves < NOTHING {
            continue;
        }
        let shown = 1.0 - hidden;
        if shown < NOTHING {
            return None;
        }
        steepest = steepest.max(moves / sqrt(shown));
    }
    Some(steepest * least_found * RANGE_ERROR_M / METRES_IN_A_MILE)
}

/// What an error in the distance to one satellite makes of the place, by its way: a symmetric
/// matrix.
struct Shares {
    rows: [[f64; 3]; 3],
}

impl Shares {
    /// For satellites with these ways from their middle. None where they tell no place.
    fn of(apart: impl Iterator<Item = [f64; 3]>) -> Option<Self> {
        let [mut ee, mut nn, mut uu, mut en, mut eu, mut nu] = [0.0; 6];
        for [e, n, u] in apart {
            ee += e * e;
            nn += n * n;
            uu += u * u;
            en += e * n;
            eu += e * u;
            nu += n * u;
        }
        let of_east = [nn * uu - nu * nu, eu * nu - en * uu, en * nu - nn * eu];
        let of_north = [of_east[1], ee * uu - eu * eu, en * eu - ee * nu];
        let of_up = [of_east[2], of_north[2], ee * nn - en * en];
        let spread = ee * of_east[0] + en * of_east[1] + eu * of_east[2];
        (spread > NOTHING).then(|| Self {
            rows: [of_east, of_north, of_up].map(|row| row.map(|part| part / spread)),
        })
    }

    fn of_error(&self, [e, n, u]: [f64; 3]) -> [f64; 3] {
        self.rows.map(|[a, b, c]| a * e + b * n + c * u)
    }
}
