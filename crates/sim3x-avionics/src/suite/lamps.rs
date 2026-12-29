//! The lamps on the units of a panel, for whoever has some to show: a cockpit, a screen or a real
//! panel. Nothing in the avionics depends on them.

use core::time::Duration;

pub use avionics_systems::lamps::Lamps;

use super::settings::DisplaySetup;

/// How long something that flashes is lit and dark together. That it is half a second each is
/// assumed.
const FLASH: Duration = Duration::from_secs(1);

/// The share of their full brightness that the lamps of a unit have on which so much light falls,
/// lux. That light alone dims them, and they stay bright enough to be seen. They are at their
/// brightest where nobody tells of it.
pub(super) fn dimmed_by(lux: Option<f32>) -> f32 {
    lux.map_or(1.0, DisplaySetup::by_photocell)
}

/// Whether something that flashes is lit `at_s` seconds.
pub(super) fn flashes(at_s: f64) -> bool {
    let so_long = Duration::try_from_secs_f64(at_s).unwrap_or_default();
    avionics_systems::lamps::flashes(so_long, FLASH)
}
