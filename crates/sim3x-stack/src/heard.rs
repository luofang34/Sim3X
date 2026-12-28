//! What the units take from the readings of the display, in the terms of their lines. A number
//! that the lines do not carry is a missing one.

use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::sensed::{GpsFix, NavGuidance, NavSignal};
use sim3x_lines::{
    Accuracy, Direction, GroundSpeed, Guidance, Height, Latitude, Longitude, Miles, NavChannel,
    Offset, PositionKind, PositionReport, Seconds, SlopeOffset, StationIdent,
};

/// The signal of a station.
pub(crate) fn signal(given: &NavSignal) -> Option<sim3x_lines::NavSignal> {
    Some(sim3x_lines::NavSignal {
        channel: NavChannel::new(given.khz).ok()?,
        ident: StationIdent::new(&given.ident).ok(),
        guidance: guidance(given.guidance)?,
        distance: given.dme_nm.and_then(|nm| Miles::new(nm).ok()),
    })
}

fn guidance(given: NavGuidance) -> Option<Guidance> {
    let direction = |deg| Direction::new(wrap_360(deg)).ok();
    Some(match given {
        NavGuidance::Vor { radial_deg } => Guidance::Vor {
            radial: direction(radial_deg)?,
        },
        NavGuidance::Localizer {
            course_deg,
            right_deg,
            up_deg,
        } => Guidance::Localizer {
            course: direction(course_deg)?,
            right: Offset::new(right_deg).ok()?,
            up: up_deg.and_then(|deg| SlopeOffset::new(deg).ok()),
        },
    })
}

/// Where the navigator finds the aircraft at `utc_s`.
pub(crate) fn position(fix: &GpsFix, utc_s: Option<f64>) -> Option<PositionReport> {
    Some(PositionReport {
        latitude: Latitude::new(fix.at.lat_deg).ok()?,
        longitude: Longitude::new(fix.at.lon_deg).ok()?,
        height: fix.altitude_ft.and_then(|ft| Height::new(ft).ok()),
        ground_speed: GroundSpeed::new(fix.ground_speed_kt).ok(),
        track: Direction::new(wrap_360(fix.track_deg)).ok(),
        kind: Some(if fix.augmented {
            PositionKind::Differential
        } else {
            PositionKind::Unaugmented
        }),
        accuracy: Accuracy::new(fix.accuracy_ft).ok(),
        utc: utc_s.and_then(|utc_s| Seconds::new(utc_s).ok()),
    })
}
