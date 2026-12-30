//! How an aircraft comes onto a localizer it meets at an angle.

use super::table::{choose, press, select_altitude, tune};
use super::*;
use crate::demo::antenna;
use crate::sensed::{NavGuidance, Sensed};

/// The published course lies to the right of where the localizer leads.
fn to_the_right(sensed: &mut Sensed) {
    for signal in sensed.nav.iter_mut().flatten() {
        if let NavGuidance::Localizer { course_deg, .. } = &mut signal.guidance {
            *course_deg += 2.2;
        }
    }
}

/// North of the localizer, `out_nm` before the antenna, meeting the true course `along_deg` at
/// `angle_deg` in a wind that carries it over the line.
fn meeting(along_deg: f64, angle_deg: f64, out_nm: f64, fault: fn(&mut Sensed)) -> Flier {
    let toward = if along_deg < 180.0 { 1.0 } else { -1.0 };
    let mut flier = Flier::at(270.0, 9.0, along_deg + toward * angle_deg);
    flier.at = antenna().moved(270.0, out_nm).moved(0.0, 2.5);
    flier.altitude_ft = 2_000.0;
    flier.wind = [-15.5, 0.0];
    flier.fault = fault;
    select_altitude(&mut flier, 5_000.0);
    tune(&mut flier, LOCALIZER_KHZ);
    choose(&mut flier, NavSource::Vloc(0));
    flier.fly(1.0);
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation],
    );
    flier
}

/// How far south of the localizer it is, metres.
fn beyond_m(flier: &Flier) -> f64 {
    -flier.at.about(antenna(), 270.0).across_nm * 1_852.0
}

/// The turn begins so early that its bank has time to come about and the wind to carry it. This
/// is the worst there is: the course it turns to leads on across the line as well.
#[test]
fn a_localizer_is_not_flown_far_beyond_when_the_wind_carries_the_turn_over_it() {
    for angle_deg in [30.0, 45.0, 60.0, 90.0] {
        let mut flier = meeting(90.0, angle_deg, 9.7, to_the_right);
        let mut most_m = 0.0_f64;
        for _ in 0..180 {
            flier.fly(1.0);
            most_m = most_m.max(beyond_m(&flier));
        }
        assert_eq!(
            flier.suite.afcs.lateral(),
            Some(Lateral::Localizer),
            "{angle_deg}"
        );
        assert!(most_m < 40.0, "at {angle_deg}: {most_m} m");
    }
}

/// Nor does it begin so early that the aircraft comes out of it short of the line and creeps
/// the rest of the way.
#[test]
fn a_turn_onto_a_localizer_ends_on_it() {
    // At a right angle to it a localizer is taken for its front course.
    let front: &[f64] = &[45.0, 60.0, 90.0];
    let back: &[f64] = &[45.0, 60.0];
    for (along_deg, out_nm, mode, angles_deg) in [
        (90.0, 9.7, Lateral::Localizer, front),
        (270.0, 4.0, Lateral::BackCourse, back),
    ] {
        for &angle_deg in angles_deg {
            let mut flier = meeting(along_deg, angle_deg, out_nm, |_| {});
            assert!(flier.fly_until(120.0, |flier| flier.suite.afcs.lateral() == Some(mode)));
            let mut away_s = 0;
            for second in 1..=120 {
                flier.fly(1.0);
                if beyond_m(&flier).abs() > 20.0 {
                    away_s = second;
                }
            }
            assert!(away_s < 45, "{mode:?} at {angle_deg}: {away_s} s");
        }
    }
}
