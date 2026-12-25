//! The air in the cabin, as the detector fitted there measures it.

use sim_geo::Geodetic;
use sim_indicate::pressure_altitude_m;
use sim_rf::RfScene;
use sim3x_avionics::aircraft::Aircraft;
use sim3x_avionics::earth::FEET_PER_METRE;
use sim3x_avionics::sensed::CabinAir;

/// What the detector of `aircraft` measures at `place`; nothing where none is fitted.
///
/// The cabin is as clean as the air outside, and is not pressurised: the detector has a
/// pressure sensor of its own, which no ice on the static port reaches.
pub(crate) fn sense(
    aircraft: &Aircraft,
    around: &RfScene<'_>,
    place: &Geodetic,
) -> Option<CabinAir> {
    aircraft.fitted.co_detector?;
    let outside = around.air_at(0.0, place).ok()?;
    Some(CabinAir {
        co_ppm: 0.0,
        altitude_ft: pressure_altitude_m(outside.pressure_pa)? * FEET_PER_METRE,
    })
}
