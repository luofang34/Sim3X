use super::{VnavPath, VnavProfile};
use crate::command::{Command, VnavCommand};
use crate::demo::{Flier, point};
use crate::navdata::{AltitudeLimit, PointKind};
use crate::sensed::NavigatorLink;
use crate::suite::alerts::Sound;
use crate::suite::fms::{NavigatorCommand, PlanCommand, PlanEdit, PlanSource};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;

fn plan(flier: &mut Flier, command: PlanCommand) {
    flier.ask(Command::Plan(command)).unwrap();
}

/// Eastbound at 6000 feet, 34 miles before the airport, along a plan whose waypoints stand
/// this far before it.
fn eastbound(source: PlanSource, waypoints: &[(&str, f64)]) -> Flier {
    let mut flier = Flier::at(270.0, 34.0, 90.0);
    flier.altitude_ft = 6_000.0;
    plan(&mut flier, PlanCommand::Source(source));
    for (ident, nm) in waypoints {
        let kind = if *ident == "KTST" {
            PointKind::Airport
        } else {
            PointKind::Fix
        };
        let point = Box::new(point(ident, kind, 270.0, *nm));
        plan(
            &mut flier,
            PlanCommand::Edit(PlanEdit::Insert(usize::MAX, point)),
        );
    }
    plan(&mut flier, PlanCommand::ActivateLeg(1));
    flier.fly(0.2);
    flier
}

/// The same with a descent to `altitude_ft` at BRAVO.
fn asked_along(source: PlanSource, altitude_ft: f64) -> Flier {
    let way = [("ALPHA", 40.0), ("BRAVO", 20.0), ("KTST", 0.0)];
    let mut flier = eastbound(source, &way);
    flier.send(Command::Vnav(VnavCommand::Messages(true)));
    flier.send(Command::Vnav(VnavCommand::Set(Some(VnavProfile {
        waypoint: "BRAVO".to_owned(),
        rate_fpm: 500.0,
        altitude_ft,
        above_waypoint: false,
        before_nm: 0.0,
    }))));
    flier.fly(0.2);
    flier
}

fn path(flier: &Flier) -> VnavPath {
    flier.suite.vnav.path.unwrap()
}

fn told(flier: &Flier, text: &str) -> bool {
    let mut messages = flier.suite.alerts.messages.iter();
    messages.any(|message| message.text == text)
}

fn heard(flier: &Flier) -> usize {
    let sounds = flier.suite.alerts.sounds.iter();
    let track = sounds.filter(|(_, sound)| *sound == Sound::VerticalTrack);
    track.count()
}

#[test]
fn a_descent_is_told_a_minute_ahead_and_its_angle_is_locked() {
    let mut flier = asked_along(PlanSource::Internal, 4_000.0);
    assert!(path(&flier).to_descent_s.unwrap() > 60.0);
    assert_eq!(heard(&flier), 0);
    let mut last = f64::INFINITY;
    while let Some(ahead) = path(&flier).to_descent_s {
        assert!(ahead < last && last > 60.0, "{ahead}");
        last = ahead;
        flier.fly(0.5);
    }
    assert!(last < 62.0, "{last}");
    assert_eq!(heard(&flier), 1);
    assert!(told(&flier, "Approaching VNAV Profile"));
    // A change of speed moves the path no longer.
    let slope = |flier: &Flier| {
        let path = path(flier);
        let height = flier.altitude_ft - path.above_ft.unwrap() - path.target_ft;
        height / path.to_target_nm
    };
    let locked = slope(&flier);
    flier.wind = [0.0, 40.0];
    flier.fly(5.0);
    assert!((slope(&flier) - locked).abs() < 1.0, "{locked}");
    assert_eq!(heard(&flier), 1);
}

#[test]
fn there_is_no_descent_below_thirty_five_knots() {
    let mut flier = asked_along(PlanSource::Internal, 4_000.0);
    assert!(flier.suite.vnav.path.is_some());
    // Eastbound against a wind that leaves little of its speed over the ground.
    flier.wind = [0.0, 34.0 - flier.tas_kt];
    flier.fly(0.2);
    assert!(flier.suite.vnav.path.is_none());
    flier.wind = [0.0, 37.0 - flier.tas_kt];
    flier.fly(0.2);
    assert!(flier.suite.vnav.path.is_some());
}

#[test]
fn a_descent_is_the_displays_own_whichever_navigator_steers() {
    for source in [PlanSource::Navigator, PlanSource::Internal] {
        let mut flier = asked_along(source, 4_000.0);
        assert_eq!(flier.suite.fms.source, source);
        assert_eq!(path(&flier).target_ft, 4_000.0);
        let begun = |flier: &Flier| flier.suite.vnav.following();
        assert!(flier.fly_until(600.0, begun), "{source:?}");
        assert_eq!(heard(&flier), 1);
    }
    // An altitude in the navigator's plan is no descent.
    let way = [("ALPHA", 40.0), ("BRAVO", 20.0), ("KTST", 0.0)];
    let mut flier = eastbound(PlanSource::Navigator, &way);
    let limit = PlanEdit::Limit(1, Some(AltitudeLimit::At(3_000.0)));
    plan(&mut flier, PlanCommand::Edit(limit));
    flier.fly(0.2);
    assert!(flier.suite.vnav.path.is_none());
}

#[test]
fn a_descent_lasts_as_long_as_its_waypoint_is_ahead() {
    // The display flies on along the navigator's plan, by choice or after a failure.
    let mut chosen = asked_along(PlanSource::Navigator, 4_000.0);
    plan(&mut chosen, PlanCommand::Source(PlanSource::Internal));
    chosen.fly(0.2);
    let mut lost = asked_along(PlanSource::Navigator, 4_000.0);
    lost.navigator = |sensed| sensed.navigator.link = NavigatorLink::Silent;
    lost.fly(0.2);
    for flier in [&chosen, &lost] {
        assert_eq!(flier.suite.fms.source, PlanSource::Internal);
        assert_eq!(path(flier).target_ft, 4_000.0);
        assert!(!told(flier, "VNAV Cancelled"));
    }
    // The navigator goes another way than the display's plan.
    plan(&mut chosen, PlanCommand::Crossfill(false));
    let clear = Command::Navigator(NavigatorCommand::Plan(PlanCommand::Clear));
    chosen.ask(clear).unwrap();
    plan(&mut chosen, PlanCommand::Source(PlanSource::Navigator));
    assert!(chosen.suite.vnav.profile.is_none());
    assert!(told(&chosen, "VNAV Cancelled"));
}

#[test]
fn the_speed_that_is_needed_is_down_to_a_target_below_and_up_to_one_above() {
    for target_ft in [4_000.0, 6_000.0, 7_500.0] {
        let flier = asked_along(PlanSource::Internal, target_ft);
        let fix = flier.suite.sensed.gps.unwrap();
        let bravo = point("BRAVO", PointKind::Fix, 270.0, 20.0).at;
        let minutes = fix.at.distance_nm(bravo) / fix.ground_speed_kt * 60.0;
        let needed = (target_ft - flier.altitude_ft) / minutes;
        let path = path(&flier);
        assert!(
            (path.required_fpm - needed).abs() < 5.0,
            "{path:?} {needed}"
        );
        // Only a descent has a path to be shown beside.
        assert!(target_ft < flier.altitude_ft || path.shown_above_ft().is_none());
    }
}
