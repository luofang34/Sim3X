//! Where the external navigator gives no vertical path.

use super::*;
use crate::demo::World;
use crate::legs::Path;
use crate::suite::afcs::AfcsKey;
use crate::suite::fms::NavigatorMessage;
use crate::suite::vnav::VnavLimit;
use alloc::format;

/// What the navigator says about the descent.
fn says(flier: &Flier) -> Option<VnavLimit> {
    let mut messages = flier.suite.fms.navigator.messages.iter();
    messages.find_map(|message| match message {
        NavigatorMessage::NoDescent(limit) => Some(*limit),
        _ => None,
    })
}

/// The aircraft is `right_nm` beside the line and flies `right_deg` off its course.
fn beside(source: PlanSource, right_nm: f64, right_deg: f64) -> Flier {
    let mut flier = asked_along(source, 4_000.0);
    flier.at = flier
        .at
        .moved(90.0 + right_nm.signum() * 90.0, right_nm.abs());
    flier.heading_true = 90.0 + right_deg;
    flier.fly(0.2);
    flier
}

#[test]
fn the_navigators_path_ends_ten_miles_beside_the_plan_and_seventy_degrees_off_its_course() {
    let limits = [
        ([9.9, 0.0], None),
        ([10.1, 0.0], Some(VnavLimit::CrossTrack)),
        ([-9.9, 0.0], None),
        ([-10.1, 0.0], Some(VnavLimit::CrossTrack)),
        ([0.0, 69.0], None),
        ([0.0, 71.0], Some(VnavLimit::TrackAngle)),
        ([0.0, -69.0], None),
        ([0.0, -71.0], Some(VnavLimit::TrackAngle)),
    ];
    for ([right_nm, right_deg], limit) in limits {
        let there = format!("{right_nm} NM, {right_deg} degrees");
        let flier = beside(PlanSource::Navigator, right_nm, right_deg);
        assert_eq!(says(&flier), limit, "{there}");
        assert_eq!(flier.suite.vnav.path.is_none(), limit.is_some(), "{there}");
        // The guide of the display names no such limits for its own.
        let flier = beside(PlanSource::Internal, right_nm, right_deg);
        assert_eq!(says(&flier), None, "{there}");
        assert!(flier.suite.vnav.path.is_some(), "{there}");
    }
}

#[test]
fn no_descent_leads_past_a_leg_that_cannot_be_flown() {
    let way = [("ALPHA", 40.0), ("BRAVO", 20.0), ("KTST", 0.0)];
    for source in [PlanSource::Navigator, PlanSource::Internal] {
        let mut flier = eastbound(source, &way);
        flier.send(Command::Vnav(VnavCommand::Set(Some(VnavProfile {
            waypoint: "KTST".to_owned(),
            rate_fpm: 500.0,
            altitude_ft: 2_000.0,
            above_waypoint: false,
            before_nm: 0.0,
        }))));
        flier.fly(0.2);
        let suite = &mut flier.suite;
        let ways: [(&[usize], bool); 4] =
            [(&[], true), (&[0], true), (&[1, 2], false), (&[2], false)];
        for (unflown, leads) in ways {
            let fix = suite.sensed.gps;
            let altitude_ft = suite.flight.altitude_ft;
            let vnav = &mut suite.vnav;
            vnav.step(&suite.fms, fix.as_ref(), altitude_ft, unflown);
            assert_eq!(vnav.path.is_some(), leads, "{source:?} {unflown:?}");
            let told = (!leads && source == PlanSource::Navigator).then_some(VnavLimit::Leg);
            assert_eq!(vnav.limit, told, "{source:?} {unflown:?}");
        }
    }
}

#[test]
fn the_navigator_gives_no_path_without_an_altitude() {
    let lost = [
        (PlanSource::Navigator, Some(VnavLimit::Altitude)),
        (PlanSource::Internal, None),
    ];
    for (source, limit) in lost {
        let mut flier = asked_along(source, 4_000.0);
        flier.fault = |sensed| sensed.air = None;
        flier.fly(0.2);
        assert_eq!(says(&flier), limit, "{source:?}");
        assert!(flier.suite.vnav.path.is_none(), "{source:?}");
    }
}

#[test]
fn the_navigators_path_comes_back_with_the_slope_it_had() {
    let mut flier = asked_along(PlanSource::Navigator, 4_000.0);
    let begun = |flier: &Flier| flier.suite.vnav.following();
    assert!(flier.fly_until(600.0, begun));
    let slope = |flier: &Flier| {
        let path = path(flier);
        let height = flier.altitude_ft - path.above_ft.unwrap() - path.target_ft;
        height / path.to_target_nm
    };
    let held = slope(&flier);
    flier.heading_true = 170.0;
    flier.fly(0.2);
    assert_eq!(says(&flier), Some(VnavLimit::TrackAngle));
    assert!(flier.suite.fms.navigator.unread);
    flier.heading_true = 90.0;
    flier.fly(0.2);
    assert_eq!(says(&flier), None);
    assert!((slope(&flier) - held).abs() < 1.0, "{held}");
    assert_eq!(heard(&flier), 1);
}

/// The altitude is wanted five miles behind BRAVO, at BRAVO itself, which has been passed, or
/// behind ALPHA, which lies further back.
#[test]
fn the_limits_hold_past_the_waypoint_until_the_descent_is_over() {
    let descents = [
        ("BRAVO", -5.0, Some(VnavLimit::TrackAngle)),
        ("BRAVO", 0.0, None),
        ("ALPHA", -5.0, None),
    ];
    for (waypoint, before_nm, limit) in descents {
        let mut flier = asked_along(PlanSource::Navigator, 4_000.0);
        let mut profile = flier.suite.vnav.profile.clone().unwrap();
        profile.waypoint = waypoint.to_owned();
        profile.before_nm = before_nm;
        flier.send(Command::Vnav(VnavCommand::Set(Some(profile))));
        let to_field = |f: &Flier| f.suite.fms.leg.as_ref().unwrap().to.ident() == "KTST";
        assert!(flier.fly_until(900.0, to_field), "{waypoint} {before_nm}");
        flier.fly(20.0);
        assert_eq!(flier.suite.vnav.path.is_some(), limit.is_some());
        assert_eq!(says(&flier), None, "{waypoint} {before_nm}");
        flier.heading_true = 180.0;
        flier.fly(0.2);
        assert_eq!(says(&flier), limit, "{waypoint} {before_nm}");
    }
}

/// What the navigator says of a descent to `waypoint`, and whether there is a path.
fn descend(flier: &mut Flier, waypoint: &str) -> (Option<VnavLimit>, bool) {
    flier.send(Command::Vnav(VnavCommand::Set(Some(VnavProfile {
        waypoint: waypoint.to_owned(),
        rate_fpm: 500.0,
        altitude_ft: 1_500.0,
        above_waypoint: false,
        before_nm: 0.0,
    }))));
    flier.fly(0.2);
    (says(flier), flier.suite.vnav.path.is_some())
}

/// A procedure turn, or a hold in its place, lies between the two times that its fix is
/// flown over.
#[test]
fn the_navigator_gives_no_path_along_a_course_reversal() {
    for (turns_at, beyond) in [("FINAL", "RW09"), ("INTER", "FINAL")] {
        let mut flier = Flier::at(300.0, 14.0, 150.0);
        flier.world = World::coded();
        flier.altitude_ft = 3_000.0;
        let approach = PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "I09Y".to_owned(),
            transition: Some(turns_at.to_owned()),
            activate: true,
        };
        let load = Command::Navigator(NavigatorCommand::Plan(approach));
        flier.ask(load).unwrap();
        assert_eq!(descend(&mut flier, turns_at), (None, true), "{turns_at}");
        let none = (Some(VnavLimit::Leg), false);
        assert_eq!(descend(&mut flier, beyond), none, "{turns_at}");
        for key in [AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude] {
            flier.send(Command::Afcs(key));
        }
        let turns = |f: &Flier| {
            let leg = f.suite.fms.leg.as_ref().unwrap();
            matches!(
                leg.to.leg().path(),
                Path::Hold { .. } | Path::Reversal { .. }
            )
        };
        assert!(flier.fly_until(900.0, turns), "{turns_at}");
        flier.fly(60.0);
        assert!(turns(&flier), "{turns_at}");
        assert_eq!(descend(&mut flier, turns_at), none, "{turns_at}");
        assert!(flier.fly_until(900.0, |f| !turns(f)), "{turns_at}");
        flier.fly(60.0);
        assert_eq!(descend(&mut flier, beyond), (None, true), "{turns_at}");
    }
}
