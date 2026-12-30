//! Where the aircraft comes to the altitude that is selected.

use sim3x_avionics::Suite;
use sim3x_chart::rings::LevelsOff;

/// It is told only of an aircraft that climbs or descends so fast, feet per minute, and that has as
/// far to go, feet.
const LEAST: f64 = 100.0;

/// Where that is, if the aircraft goes on along its track as it climbs or descends now. None while
/// it does not go there, or nobody knows where it is.
#[must_use]
pub fn levels_off(suite: &Suite) -> Option<LevelsOff> {
    let fix = suite.sensed.gps?;
    let vs_fpm = suite.sensed.air?.vs_fpm;
    let to_go_ft = suite.selections.altitude_ft? - suite.flight.altitude_ft?;
    let goes_there = (to_go_ft > 0.0) == (vs_fpm > 0.0);
    (goes_there && vs_fpm.abs() >= LEAST && to_go_ft.abs() >= LEAST).then_some(LevelsOff {
        from: fix.at,
        track_deg: fix.track_deg,
        nm: to_go_ft / vs_fpm / 60.0 * fix.ground_speed_kt,
    })
}
