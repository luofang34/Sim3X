//! Legs that lead past the line of the next one, which is then flown to.

use crate::earth::{LatLon, wrap_180};
use crate::legs::{Code, Leg, Moving, Path, Wind};

use super::intercepts::{DT_S, LINE_DEG, at_line, fly_until, meeting};
use super::{PLACES, TURNING, Trial, WINDS};

/// Flies `legs`, whose first one does not meet the line of the second: how long it holds its
/// course before the second is active, seconds, and how far along that line, which leads to
/// `at`, it first comes to it, nautical miles.
fn missing(legs: &[Leg], aircraft: &mut Trial, at: LatLon, knows_wind: bool) -> (f64, f64) {
    let course_deg = match *legs[0].path() {
        Path::Course { deg, .. } | Path::Heading { deg } => deg,
        _ => panic!("a leg by course or heading"),
    };
    let is_heading = matches!(legs[0].path(), Path::Heading { .. });
    let told = |mut told: Moving| {
        if !knows_wind {
            // As without air data: the speed over the ground is all there is.
            told.pace.airspeed_kt = told.pace.ground_kt(told.track_deg);
            told.pace.wind = WINDS[0];
        }
        told
    };
    let (mut held_s, mut met_nm) = (0.0_f64, None);
    fly_until(legs, aircraft, told, |flown, aircraft, _| {
        assert!(!flown.waits_for_crew(legs));
        if flown.leg() == 0 {
            let track_deg = aircraft.moving(TURNING).track_deg;
            let now_deg = if is_heading {
                aircraft.heading_deg
            } else {
                track_deg
            };
            let is_held = wrap_180(now_deg - course_deg).abs() < 3.0;
            held_s = if is_held { held_s + DT_S } else { 0.0 };
        } else if at_line(aircraft.at, at).abs() < 0.02 {
            met_nm.get_or_insert(aircraft.at.about(at, LINE_DEG).along_nm);
        }
        flown.leg() == 1 && flown.to_go_nm(aircraft.at) <= 0.0
    });
    (held_s, met_nm.expect("it comes to the line"))
}

#[test]
fn a_line_that_is_not_met_is_come_back_to_after_ten_seconds() {
    let at = PLACES[0];
    // Away from the line, along it, and across it behind its fix.
    let away = at.moved(LINE_DEG + 180.0, 9.0).moved(LINE_DEG + 90.0, 1.0);
    let beyond = at.moved(LINE_DEG, 4.0).moved(LINE_DEG + 90.0, 3.0);
    let ways = [
        (away, 100.0, true),
        (away, LINE_DEG, true),
        (beyond, 340.0, false),
    ];
    for (from, course_deg, is_before) in ways {
        for (code, wind, knows_wind) in [
            (Code::Ci, WINDS[0], true),
            (Code::Ci, WINDS[1], true),
            (Code::Ci, WINDS[2], true),
            (Code::Vi, WINDS[0], true),
            (Code::Vi, WINDS[1], true),
            (Code::Vi, WINDS[2], true),
            (Code::Vi, WINDS[1], false),
            (Code::Vi, WINDS[2], false),
        ] {
            let (legs, _) = meeting(code, at, course_deg, 5.0);
            let mut aircraft = Trial::new(from, course_deg, 90.0, wind);
            let (held_s, met_nm) = missing(&legs, &mut aircraft, at, knows_wind);
            let case = std::format!("{code:?} {course_deg} {wind:?} {knows_wind}");
            assert!((9.5..11.0).contains(&held_s), "{case}: {held_s}");
            assert!(aircraft.at.distance_nm(at) < 0.05, "{case}");
            assert_eq!(met_nm < -3.0, is_before, "{case}: {met_nm}");
        }
    }
}

#[test]
fn a_line_that_a_new_wind_leads_away_from_is_given_up() {
    let at = PLACES[0];
    let from = at.moved(LINE_DEG + 180.0, 12.0).moved(LINE_DEG + 90.0, 1.0);
    let heading_deg = LINE_DEG - 10.0;
    let (legs, _) = meeting(Code::Vi, at, heading_deg, 5.0);
    let mut aircraft = Trial::new(from, heading_deg, 90.0, WINDS[0]);
    let mut over_s = 0.0;
    let told = |told| told;
    fly_until(&legs, &mut aircraft, told, |flown, aircraft, time_s| {
        if time_s < 60.0 {
            assert!(flown.leg() == 0 && !flown.row().missed);
        } else {
            // From the left, and stronger than the heading makes up for.
            aircraft.wind = Wind {
                from_deg: LINE_DEG - 90.0,
                kt: 30.0,
            };
            over_s = time_s - 60.0;
        }
        flown.leg() == 1
    });
    assert!((10.0..20.0).contains(&over_s), "{over_s}");
}
