//! The standby display and the display. It measures for itself, and receives its shared bugs
//! (altimeter setting, selected heading, selected altitude) plus external navigation and wind
//! feeds for the HSI page (190-01112-12 Rev. M, sec. 2.2 and 2.3).

use sim3x_avionics::Suite;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::sensed::{
    GpsFix, NavGuidance, NavSignal, NavigatorLink, Sensed, Standby, StandbyBugs,
};
use sim3x_avionics::suite::nav::{
    Bearing, BearingSource, NavSource, SourceKind, ToFrom as AvionicsToFrom,
};
use sim3x_standby::{
    Air, Attitude, BearingKind, BearingPointer, Ground, Heading, Inputs, Nav, NavKind,
    StandbyDisplay, ToFrom, View, Wind,
};

use crate::broken::Broken;
use crate::light::light;
use crate::stack::Fed;
use crate::{Stack, Told};

impl Stack {
    /// External navigation guidance for the standby HSI page from `suite`. Nothing without the
    /// unit or when neither a valid course nor any bearing pointer is configured.
    #[must_use]
    pub fn standby_nav(&self, suite: &Suite) -> Option<Nav> {
        self.standby()?;
        let cdi = suite.nav.cdi;
        let kind = match cdi.kind {
            SourceKind::Gps => NavKind::Gps,
            SourceKind::Vor => NavKind::Vor,
            SourceKind::Localizer => NavKind::Loc,
        };
        let distance_nm = match suite.nav.source {
            NavSource::Gps => suite.fms.guidance.and_then(|guidance| guidance.distance_nm),
            NavSource::Vloc(_) => cdi.station_nm,
        };
        let to_from = cdi.flag.map(|flag| match flag {
            AvionicsToFrom::To => ToFrom::To,
            AvionicsToFrom::From => ToFrom::From,
        });
        let scale = (kind == NavKind::Gps)
            .then(|| suite.fms.phase_label())
            .filter(|label| !label.is_empty());
        let mut bearings = [None; 2];
        for ((out, source), reading) in bearings
            .iter_mut()
            .zip(suite.nav.bearing_sources)
            .zip(&suite.nav.bearings)
        {
            *out = bearing_pointer(source, reading, &suite.sensed.nav);
        }
        let course_deg = cdi.course();
        let has_data =
            course_deg.is_some() || cdi.right.is_some() || bearings.iter().any(Option::is_some);
        has_data.then_some(Nav {
            kind,
            course_deg,
            deviation: cdi.right,
            to_from,
            distance_nm,
            scale,
            bearings,
        })
    }

    /// Wind vector in magnetic degrees for the standby HSI page from `suite`. Nothing without the
    /// unit or when the display has no wind estimate.
    #[must_use]
    pub fn standby_wind(&self, suite: &Suite) -> Option<Wind> {
        self.standby()?;
        let wind = suite.flight.wind?;
        let speed_kt = wind.speed_kt();
        speed_kt.is_finite().then(|| Wind {
            speed_kt,
            from_deg: wrap_360(wind.from_deg() - suite.flight.variation_deg),
        })
    }
}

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
    let hears_navigator = sensed.navigator.link != NavigatorLink::Silent;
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
        hears_navigator,
        ground: sensed
            .navigator
            .fix
            .map(|fix| ground(&fix, given.variation_deg)),
        nav: given.nav.filter(|_| hears_navigator),
        wind: given.wind.filter(|_| hears_navigator),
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

/// Converts one display bearing pointer into the standby unit's copyable form.
fn bearing_pointer(
    source: BearingSource,
    reading: &Bearing,
    receivers: &[Option<NavSignal>],
) -> Option<BearingPointer> {
    let kind = match source {
        BearingSource::Off => return None,
        BearingSource::Gps => BearingKind::Gps,
        BearingSource::Vloc(index) => {
            let is_loc = receivers
                .get(usize::from(index))
                .and_then(Option::as_ref)
                .is_some_and(|signal| matches!(signal.guidance, NavGuidance::Localizer { .. }));
            if is_loc {
                BearingKind::Loc
            } else {
                BearingKind::Vor
            }
        }
        BearingSource::NearestAirport => BearingKind::NearestAirport,
        BearingSource::BestAirport => BearingKind::BestAirport,
    };
    Some(BearingPointer {
        kind,
        bearing_deg: reading.bearing_deg,
        distance_nm: reading.distance_nm,
    })
}

/// The motion that the navigator found, to magnetic north, which lies `variation_deg` east of the
/// true one.
fn ground(fix: &GpsFix, variation_deg: f64) -> Ground {
    Ground {
        speed_kt: fix.ground_speed_kt,
        track_deg: wrap_360(fix.track_deg - variation_deg),
    }
}
