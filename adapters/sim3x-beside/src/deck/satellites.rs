//! The navigation satellites in view.
//!
//! The simulators give a position and say nothing of where it comes from. The satellites are
//! therefore those of a nominal constellation, six planes on circular orbits, over the place and
//! at the time that the simulator tells.

#[cfg(test)]
mod tests;

use std::f64::consts::TAU;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::sensed::{GpsFix, Reception, Satellite};

const PLANES: u8 = 6;
const PER_PLANE: u8 = 5;
const ORBIT_RADIUS_M: f64 = 26_559_700.0;
const EARTH_RADIUS_M: f64 = 6_371_000.0;
const INCLINATION_DEG: f64 = 55.0;
/// Half a sidereal day: every satellite passes the same ground track again each day.
const PERIOD_S: f64 = 43_082.05;
const SIDEREAL_DAY_S: f64 = 86_164.1;
/// Below this elevation the receiver does not use a satellite, degrees.
const MASK_DEG: f64 = 7.5;
/// How strong a satellite on the horizon is, dB-Hz, and how much more one overhead. Assumed, and
/// about what the receiver of Simulate makes of the power that IS-GPS-200 states.
const LOWEST_DB_HZ: f64 = 38.0;
const HIGHER_DB: f64 = 8.0;

/// The satellites above the horizon of a receiver that has a `fix` at the time `utc_s`, in order
/// of their numbers.
pub(super) fn in_view(fix: &GpsFix, utc_s: f64) -> Vec<Satellite> {
    let LatLon { lat_deg, lon_deg } = fix.at;
    let (sin_lat, cos_lat) = lat_deg.to_radians().sin_cos();
    let (sin_lon, cos_lon) = lon_deg.to_radians().sin_cos();
    let up = [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat];
    let east = [-sin_lon, cos_lon, 0.0];
    let north = [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat];
    let seen = |index: u8| {
        let place = position_m(index, utc_s);
        let along = |axis| dot(place, axis);
        // The receiver is on the axis that points up.
        let (above, east, north) = (along(up) - EARTH_RADIUS_M, along(east), along(north));
        let elevation = above.atan2(east.hypot(north));
        let elevation_deg = elevation.to_degrees();
        let is_high_enough = elevation_deg >= MASK_DEG;
        (elevation_deg > 0.0).then(|| Satellite {
            prn: index + 1,
            elevation_deg: elevation_deg as f32,
            azimuth_deg: east.atan2(north).to_degrees().rem_euclid(360.0) as f32,
            signal_db_hz: Some((LOWEST_DB_HZ + HIGHER_DB * elevation.sin()) as f32),
            reception: if is_high_enough {
                Reception::Used
            } else {
                Reception::Ready
            },
            is_corrected: is_high_enough && fix.augmented,
        })
    };
    (0..PLANES * PER_PLANE).filter_map(seen).collect()
}

fn dot([a, b, c]: [f64; 3], [x, y, z]: [f64; 3]) -> f64 {
    a * x + b * y + c * z
}

/// Where a satellite is from the middle of the earth, by axes that turn with it.
fn position_m(index: u8, utc_s: f64) -> [f64; 3] {
    let (plane, slot) = (f64::from(index / PER_PLANE), f64::from(index % PER_PLANE));
    // Neighbouring planes are staggered so that the gaps of one lie beside the satellites of
    // the next.
    let phase = TAU * (slot / f64::from(PER_PLANE) + plane * 0.11 + utc_s / PERIOD_S);
    let node = TAU * (plane / f64::from(PLANES) - utc_s / SIDEREAL_DAY_S);
    let (sin_phase, cos_phase) = phase.sin_cos();
    let (sin_tilt, cos_tilt) = INCLINATION_DEG.to_radians().sin_cos();
    let (sin_node, cos_node) = node.sin_cos();
    let across = sin_phase * cos_tilt;
    [
        ORBIT_RADIUS_M * (cos_phase * cos_node - across * sin_node),
        ORBIT_RADIUS_M * (cos_phase * sin_node + across * cos_node),
        ORBIT_RADIUS_M * sin_phase * sin_tilt,
    ]
}
