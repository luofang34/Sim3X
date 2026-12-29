//! What the receiver of the navigator makes of the satellites.

use sim3x_avionics::sensed::{GpsFix, Satellite as Seen, horizontal_dilution};
use sim3x_lines::{Direction, Seconds};
use sim3x_navigator::{Provider, Quality, Satellite, Satellites, Tracking};

use crate::ToNavigator;
use crate::heard;

const FEET_PER_NM: f64 = 6_076.12;
/// The uncertainty of a height by satellite, as so many times that of the place. Assumed.
const UPWARDS: f64 = 1.5;

/// What it receives while it finds the aircraft at `fix`.
pub(super) fn received(fix: Option<&GpsFix>, given: &ToNavigator) -> Satellites {
    let clock = given.clock_utc_s;
    Satellites {
        report: fix.and_then(|fix| heard::position(fix, clock)),
        are_too_few: fix.is_none(),
        is_erroneous: false,
        has_lost_integrity: fix.is_some_and(|fix| fix.integrity_lost),
        searches_long: false,
        seen: given
            .seen
            .map(|seen| seen.and_then(|seen| satellite(&seen, fix))),
        quality: fix.and_then(|fix| quality(fix, given)),
        // Which of the providers it is the readings do not tell.
        corrected_by: fix.filter(|fix| fix.augmented).map(|_| Provider::Waas),
        predicted: given.predicted,
        clock: clock.and_then(|utc_s| Seconds::new(utc_s).ok()),
    }
}

fn satellite(seen: &Seen, fix: Option<&GpsFix>) -> Option<Satellite> {
    Some(Satellite {
        number: seen.prn,
        azimuth: Direction::new(seen.azimuth_deg.into()).ok()?,
        elevation: seen.elevation_deg.into(),
        strength: seen.signal.into(),
        tracking: match (seen.used, fix.is_some()) {
            (true, true) => Tracking::Used,
            (true, false) => Tracking::Collecting,
            (false, _) => Tracking::Searching,
        },
        is_corrected: seen.used && fix.is_some_and(|fix| fix.augmented),
    })
}

fn quality(fix: &GpsFix, given: &ToNavigator) -> Option<Quality> {
    Some(Quality {
        uncertainty_nm: fix.accuracy_ft / FEET_PER_NM,
        dilution: horizontal_dilution(given.seen.iter().flatten())?,
        vertical_ft: fix.accuracy_ft * UPWARDS,
        horizontal_ft: fix.accuracy_ft,
    })
}
