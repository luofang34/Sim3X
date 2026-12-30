//! What the receiver of the navigator makes of the satellites.

use sim3x_avionics::sensed::failures::{Failure, Failures, NavigatorFailure};
use sim3x_avionics::sensed::{GpsFix, Reception, Satellite as Seen, Sensed, horizontal_dilution};
use sim3x_lines::{Direction, Seconds};
use sim3x_navigator::{Provider, Quality, Satellite, Satellites, Tracking};

use crate::ToNavigator;
use crate::heard;

const FEET_PER_NM: f64 = 6_076.12;
/// The uncertainty of a height by satellite, as so many times that of the place, when the
/// receiver does not report its own. Assumed.
const UPWARDS: f64 = 1.5;

/// What it receives with the fix that is `sensed` for it, by what is `given` to it and what of
/// `failures` has begun.
pub(super) fn received(sensed: &Sensed, given: &ToNavigator, failures: &Failures) -> Satellites {
    let fix = sensed.navigator.fix.as_ref();
    let mut seen = given.seen;
    for failure in failures.failed(sensed.uptime_s) {
        let satellites = seen.iter_mut().flatten();
        match failure {
            Failure::Satellites(failure) => failure.befalls(satellites),
            Failure::Navigator(NavigatorFailure::Position) => {
                satellites.for_each(|satellite| *satellite = satellite.unheard());
            }
            _ => {}
        }
    }
    let clock = given.clock_utc_s;
    Satellites {
        report: fix.and_then(|fix| heard::position(fix, clock)),
        are_too_few: fix.is_none(),
        is_erroneous: false,
        has_lost_integrity: fix.is_some_and(|fix| fix.integrity_lost),
        searches_long: false,
        seen: seen.map(|seen| seen.and_then(|seen| satellite(&seen, fix))),
        quality: fix.map(|fix| Quality {
            uncertainty_nm: fix.accuracy_ft / FEET_PER_NM,
            dilution: horizontal_dilution(seen.iter().flatten()),
            vertical_ft: fix.height_accuracy_ft.unwrap_or(fix.accuracy_ft * UPWARDS),
            horizontal_ft: fix.accuracy_ft,
        }),
        // Which of the providers it is the readings do not tell.
        corrected_by: fix.filter(|fix| fix.augmented).map(|_| Provider::Waas),
        predicted: given.predicted,
        clock: clock.and_then(|utc_s| Seconds::new(utc_s).ok()),
    }
}

fn satellite(seen: &Seen, fix: Option<&GpsFix>) -> Option<Satellite> {
    let is_corrected = fix.is_some_and(|fix| fix.augmented);
    let seen = if is_corrected {
        *seen
    } else {
        seen.without_corrections()
    };
    // Fig. 15-6 of 190-01004-03 Rev. P has the sign on one that is ready as well, and on one that
    // sends them and is in use. No text of the guide says so.
    let is_corrected = seen.is_corrected
        || match seen.reception {
            Reception::Ready => is_corrected && !seen.sends_corrections(),
            Reception::Used => seen.sends_corrections(),
            Reception::Sought | Reception::Collecting | Reception::Excluded => false,
        };
    Some(Satellite {
        number: seen.prn,
        azimuth: Direction::new(seen.azimuth_deg.into()).ok()?,
        elevation: seen.elevation_deg.into(),
        strength: seen.bar().into(),
        tracking: match seen.reception {
            Reception::Sought => Tracking::Searching,
            Reception::Collecting => Tracking::Collecting,
            Reception::Excluded => Tracking::Excluded,
            Reception::Ready => Tracking::Ready,
            // A unit that has lost its place uses nothing, whatever the others do.
            Reception::Used if fix.is_none() => Tracking::Collecting,
            Reception::Used => Tracking::Used,
        },
        is_corrected,
    })
}
