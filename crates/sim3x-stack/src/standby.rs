//! The standby display and the display. It measures for itself, so nothing of the display reaches it
//! but what is set on both: the altimeter setting, the selected heading and the selected altitude.

use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::sensed::{GpsFix, NavigatorLink, Sensed, Standby, StandbyBugs};
use sim3x_standby::{Air, Attitude, Ground, Heading, Inputs, StandbyDisplay, View};

use crate::Told;
use crate::broken::Broken;
use crate::light::light;
use crate::stack::Fed;

/// Gives it what it measures, and the display's readings what it says of that.
pub(crate) fn step(
    own: &mut Fed<StandbyDisplay>,
    told: &Told,
    broken: Broken,
    sensed: &mut Sensed,
    dt_s: f64,
) {
    let given = &told.standby;
    let measured = given.measured.unwrap_or_default();
    let attitude = measured.attitude.filter(|_| !broken.standby_attitude);
    let air = measured.air.filter(|_| !broken.standby_air);
    let inputs = Inputs {
        is_fed: own.follow(told.feeds.standby, dt_s),
        is_broken: broken.standby,
        power_is_down: given.power_is_down,
        knob_is_down: given.knob_is_down,
        attitude: attitude.map(|it| Attitude {
            pitch_deg: it.pitch_deg,
            roll_deg: it.roll_deg,
            turn_rate_dps: it.turn_rate_dps,
            lateral_g: it.lateral_g,
        }),
        heading: attitude.and_then(|it| {
            Some(Heading {
                deg: it.heading_deg?,
                is_doubtful: it.heading_doubtful,
            })
        }),
        air: air.map(|it| Air {
            ias_kt: it.ias_kt,
            pressure_alt_ft: it.pressure_alt_ft,
            vertical_fpm: it.vs_fpm,
        }),
        hears_navigator: sensed.navigator.link != NavigatorLink::Silent,
        ground: sensed
            .navigator
            .fix
            .map(|fix| ground(&fix, given.variation_deg)),
        cockpit_light: light(sensed),
    };
    own.unit.step(&inputs, dt_s);
    let says = |view: View| Standby {
        air: air.filter(|_| view.air.is_some()),
        attitude: attitude.filter(|_| view.horizon.attitude().is_some()),
        baro_inhg: Some(own.unit.setting_inhg()),
        bugs: Some(StandbyBugs {
            heading_deg: own.unit.selected_heading().map(f64::from),
            altitude_ft: own.unit.selected_altitude().map(f64::from),
        }),
    };
    sensed.standby = own.unit.view().map(says);
}

/// The motion that the navigator found, to magnetic north, which lies `variation_deg` east of the
/// true one.
fn ground(fix: &GpsFix, variation_deg: f64) -> Ground {
    Ground {
        speed_kt: fix.ground_speed_kt,
        track_deg: wrap_360(fix.track_deg - variation_deg),
    }
}
