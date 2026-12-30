//! Where terrain heights come from, backed by `avionics_navpacks`.

#[cfg(test)]
mod tests;

pub use avionics_navpacks::{TerrainHeights, ellipsoidal_to_msl_ft, is_ground};
use sim_geo::Geodetic;
use sim_scenery::ElevationSource;
use sim3x_avionics::earth::LatLon;

/// The heights of a scenery source that measures from the WGS84 ellipsoid, taken to mean
/// sea level with the EGM96 geoid.
#[derive(Debug, Clone)]
pub struct EllipsoidalTerrain<E>(
    /// The scenery source.
    pub E,
);

impl<E: ElevationSource + Send + Sync> TerrainHeights for EllipsoidalTerrain<E> {
    fn height_msl_ft(&self, at: LatLon) -> Option<f64> {
        let position = Geodetic::from_degrees(at.lat_deg, at.lon_deg, 0.0);
        let ellipsoidal_m = match self.0.ground_height_m(&position) {
            Ok(height) => height?,
            Err(error) => {
                tracing::debug!(%error, at.lat_deg, at.lon_deg, "no terrain height");
                return None;
            }
        };
        Some(ellipsoidal_to_msl_ft(at, ellipsoidal_m))
    }
}
