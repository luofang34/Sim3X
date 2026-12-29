//! The published altitudes that clear the country around the aircraft and along its leg.

#[cfg(test)]
mod tests;

use libm::{ceil, cos, floor};
use serde::{Deserialize, Serialize};

use crate::earth::LatLon;
use crate::navdata::NavDb;

/// How far to each side they hold, nautical miles.
const REACH_NM: f64 = 10.0;
/// The same in degrees of latitude, with a little to spare.
const REACH_DEG: f64 = 0.17;
/// Distance between two looks along the leg, nautical miles.
const STEP_NM: f64 = 1.0;

/// Altitudes published for the squares of one degree the aircraft can come over, feet above
/// mean sea level.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct SafeAltitudes {
    /// Within ten nautical miles of the aircraft.
    pub around_ft: Option<f64>,
    /// Within ten nautical miles of the leg being flown.
    pub route_ft: Option<f64>,
}

impl SafeAltitudes {
    /// They for an aircraft at `at` whose leg ends at `leg_end`.
    #[must_use]
    pub fn from(at: LatLon, leg_end: Option<LatLon>, db: &dyn NavDb) -> Self {
        let route = leg_end.and_then(|end| {
            let (course, nm) = (at.course_deg(end), at.distance_nm(end));
            let looks = ceil(nm / STEP_NM) as u32;
            let mut along = (0..=looks).map(|look| (f64::from(look) * STEP_NM).min(nm));
            along.try_fold(f64::MIN, |high, nm| {
                highest(at.moved(course, nm), db).map(|here| high.max(here))
            })
        });
        Self {
            around_ft: highest(at, db),
            route_ft: route,
        }
    }
}

/// The highest of the altitudes of the squares that come within [`REACH_NM`] of `at`. While
/// one of them has none there is no highest: it could be that one.
fn highest(at: LatLon, db: &dyn NavDb) -> Option<f64> {
    let [south, north] = [-REACH_DEG, REACH_DEG].map(|by| (at.lat_deg + by).clamp(-90.0, 89.9));
    // The meridians are closest together where the circle is nearest to a pole.
    let narrowest = cos(south.abs().max(north.abs()).to_radians());
    let half = (REACH_DEG / narrowest).min(180.0);
    let mut high = None;
    for south in floor(south) as i16..=floor(north) as i16 {
        for west in floor(at.lon_deg - half) as i16..=floor(at.lon_deg + half) as i16 {
            if away_nm(at, [south, west]) > REACH_NM {
                continue;
            }
            // Beyond the 180th meridian the numbers begin again.
            let corner = [south, (west + 180).rem_euclid(360) - 180];
            let published = db.grid_altitude_ft(corner)?;
            high = Some(high.map_or(published, |high: f64| high.max(published)));
        }
    }
    high
}

/// How far `at` is from the nearest place of the square whose south-west corner this is.
fn away_nm(at: LatLon, corner: [i16; 2]) -> f64 {
    let [south, west] = corner.map(f64::from);
    let nearest = LatLon::new(
        at.lat_deg.clamp(south, south + 1.0),
        at.lon_deg.clamp(west, west + 1.0),
    );
    at.distance_nm(nearest)
}
