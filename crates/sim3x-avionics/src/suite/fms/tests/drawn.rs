//! The lines of a plan as they are drawn.

use super::legs::published;
use super::steering::{at_navigator, plan};
use crate::demo::{Flier, World, called, point};
use crate::earth::{LatLon, wrap_180};
use crate::legs::{Code, End, Fix, Given, Leg, Path, Segment};
use crate::navdata::{FixRole, PointKind, ProcedureKind, ProcedureLeg};
use crate::suite::fms::{LegLine, Mark, PlanCommand, PlanLeg, PlanSource};
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::vec::Vec;

pub(super) fn at(course_deg: f64, nm: f64) -> LatLon {
    point("", PointKind::Fix, course_deg, nm).at
}

pub(super) fn is_near(a: LatLon, b: LatLon) -> bool {
    a.distance_nm(b) < 0.001
}

/// The lines of the plan that steers, one after the other.
pub(super) fn drawn(flier: &Flier) -> Vec<LegLine> {
    flier.suite.plan_lines().iter().cloned().collect()
}

/// The way flown along a row of lines: of a hold entered otherwise than round its pattern,
/// the way into it.
fn pieces(lines: &[LegLine]) -> Vec<Segment> {
    let flown = |line: &LegLine| {
        let is_entered = line
            .strokes
            .iter()
            .any(|stroke| stroke.mark == Mark::Arrows);
        let strokes = line.strokes.iter();
        let strokes = strokes.filter(move |stroke| !(is_entered && stroke.mark == Mark::Dots));
        let pieces = strokes.flat_map(|stroke| stroke.pieces.clone());
        pieces.collect::<Vec<_>>()
    };
    lines.iter().flat_map(flown).collect()
}

/// Asserts that each piece begins where the one before it ends, on the same course.
fn assert_joined(lines: &[LegLine], told: &str) {
    let pieces = pieces(lines);
    for (a, b) in pieces.iter().zip(pieces.iter().skip(1)) {
        assert!(is_near(a.end(), b.start()), "{told}: {a:?} {b:?}");
    }
}

/// Toward the east at 105 knots, thirty miles west of the field, with `legs` in the plan of
/// the external navigator.
pub(super) fn before(legs: Vec<PlanLeg>, active: usize) -> Flier {
    let mut flier = Flier::at(270.0, 30.0, 90.0);
    flier.suite.fms.navigator.flown.plan.legs = legs;
    let begins = at_navigator(PlanCommand::ActivateLeg(active));
    flier.ask(begins).unwrap();
    flier.fly(0.1);
    flier
}

#[test]
fn a_whole_approach_is_one_line_from_piece_to_piece() {
    for key in ["I09Y", "R09Y"] {
        for transition in ["INTER", "FINAL", "NORTH"] {
            let told = format!("{key} {transition}");
            let mut flier = Flier::at(300.0, 20.0, 120.0);
            flier.world = World::coded();
            let approach = PlanCommand::Load {
                airport: "KTST".to_owned(),
                key: key.to_owned(),
                transition: Some(transition.to_owned()),
                activate: true,
            };
            flier.ask(at_navigator(approach)).unwrap();
            flier.fly(0.1);
            let lines = drawn(&flier);
            assert_joined(&lines, &told);
            // Every leg of the plan has its line, and only the first is flown.
            let legs = &flier.suite.fms.plan.legs;
            let indices: Vec<_> = lines.iter().map(|line| line.index.unwrap()).collect();
            let turns_back = |index: &usize| legs[*index].is_hold() || *index == 0;
            assert!(
                (0..legs.len()).all(|leg| indices.contains(&leg)),
                "{told} {indices:?}"
            );
            assert!(turns_back(&0) && lines[0].is_active);
            assert!(lines.iter().skip(1).all(|line| !line.is_active));
        }
    }
}

#[test]
fn legs_behind_the_active_one_are_drawn_and_a_point_outside_the_plan_too() {
    let fix = |ident: &str, place| published(Code::Tf, ident, place, Given::default());
    let legs = || {
        let places = [
            at(270.0, 40.0),
            at(270.0, 25.0),
            at(0.0, 10.0),
            at(90.0, 10.0),
        ];
        let named = ["ONE", "TWO", "THREE", "FOUR"].into_iter().zip(places);
        named.map(|(ident, at)| fix(ident, at)).collect::<Vec<_>>()
    };
    let mut flier = before(legs(), 1);
    let numbers = |flier: &Flier| -> Vec<_> {
        let lines = drawn(flier);
        lines
            .iter()
            .map(|line| (line.index, line.is_active))
            .collect()
    };
    let expected = [(Some(1), true), (Some(2), false), (Some(3), false)];
    assert_eq!(numbers(&flier), expected);
    flier
        .ask(at_navigator(PlanCommand::ActivateLeg(3)))
        .unwrap();
    flier.fly(0.1);
    let expected = [(Some(1), false), (Some(2), false), (Some(3), true)];
    assert_eq!(numbers(&flier), expected);
    // Behind and ahead of the active leg the turns at the points are cut.
    let lines = drawn(&flier);
    assert!(
        lines[0]
            .pieces
            .iter()
            .any(|piece| piece.radius_nm().is_some())
    );
    let aside = point("ASIDE", PointKind::Fix, 200.0, 20.0);
    let direct = PlanCommand::DirectTo(alloc::boxed::Box::new(aside.clone()), None);
    flier.ask(at_navigator(direct)).unwrap();
    flier.fly(0.1);
    let mut expected: Vec<_> = (1..4).map(|leg| (Some(leg), false)).collect();
    expected.push((None, true));
    assert_eq!(numbers(&flier), expected);
    let to = drawn(&flier).last().unwrap().pieces.last().unwrap().end();
    assert!(is_near(to, aside.at));
}

/// Until the crew goes on, the way ends over the point, however the missed approach turns
/// there.
#[test]
fn the_way_to_the_missed_approach_point_cuts_no_corner() {
    let along = |ident: &str, place, role| {
        let fix = Fix {
            ident: crate::demo::called(ident),
            at: place,
        };
        let given = Given {
            fix: Some(fix),
            ..Given::default()
        };
        let mut leg = Leg::coded(Code::Tf, &given).unwrap();
        leg.role = role;
        PlanLeg::published(ProcedureLeg { leg, point: None }, ProcedureKind::Approach)
    };
    let point = at(270.0, 10.0);
    let legs = [
        along("BEGIN", at(270.0, 20.0), FixRole::Final),
        along("POINT", point, FixRole::MissedApproachPoint),
        along("ASIDE", at(0.0, 10.0), FixRole::Missed),
    ];
    let lines = drawn(&before(legs.into(), 0));
    let ends = lines[1].pieces.last().unwrap().end();
    assert!(is_near(ends, point), "{:?}", lines[1]);
}

/// Between the two ends of the final segment every leg goes down one path.
#[test]
fn the_published_descent_goes_on_past_a_step_down_fix() {
    let mut flier = Flier::at(270.0, 14.0, 90.0);
    flier.world = World::coded();
    let approach = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: None,
        activate: true,
    };
    flier.ask(at_navigator(approach)).unwrap();
    let fms = &flier.suite.fms;
    let legs = fms.plan.legs.iter().enumerate();
    let down: Vec<_> = legs
        .filter(|(index, _)| fms.published_ft(*index, at(270.0, 3.0)).is_some())
        .map(|(_, leg)| leg.ident())
        .collect();
    assert_eq!(down, ["FINAL", "STEPD", "RW09"]);
}

#[test]
fn a_held_course_runs_through_its_point_to_both_sides() {
    let to = published(Code::Tf, "TWO", at(270.0, 10.0), Given::default());
    let mut flier = before([to].into(), 0);
    flier
        .ask(at_navigator(PlanCommand::Obs(Some(56.0))))
        .unwrap();
    flier.fly(0.1);
    let lines = drawn(&flier);
    let [to_point, beyond] = &lines[0].pieces[..] else {
        panic!("{lines:?}");
    };
    let from = to_point.start();
    // The variation is eleven degrees west.
    let true_deg = from.course_deg(at(270.0, 10.0));
    assert!(wrap_180(true_deg - 45.0).abs() < 1.0, "{true_deg}");
    assert!(is_near(to_point.end(), at(270.0, 10.0)));
    assert!((to_point.length_nm() - 60.0).abs() < 0.01 && (beyond.length_nm() - 60.0).abs() < 0.01);
    // Twenty miles before the point by the way the aircraft came, and less along the course.
    let to_go_nm = lines[0].to_go_nm.unwrap();
    assert!(
        (to_go_nm - 20.0 * libm::cos(45.0_f64.to_radians())).abs() < 0.1,
        "{to_go_nm}"
    );
}

#[test]
fn the_display_draws_its_own_plan_from_place_to_place() {
    let mut flier = Flier::at(300.0, 20.0, 120.0);
    flier.world = World::coded();
    let approach = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: Some("NORTH".to_owned()),
        activate: true,
    };
    flier.ask(at_navigator(approach)).unwrap();
    flier.fly(0.1);
    flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
    flier.fly(0.1);
    let lines = drawn(&flier);
    assert_eq!(lines.len(), flier.suite.fms.plan.legs.len());
    let is_straight = |line: &LegLine| matches!(line.pieces[..], [Segment::Line { .. }]);
    assert!(lines.iter().all(is_straight));
}

/// A leg along the track to `place` that no place ends, which no database gives. There is no
/// way along it where it begins at that place: a track of no length has no course.
pub(super) fn without_way(place: LatLon) -> PlanLeg {
    const CREW: u8 = 6;
    let ident = called("NOWAY");
    let mut leg = postcard::to_allocvec(&Leg::track(Fix { ident, at: place })).unwrap();
    // The path has the first byte, and what ends the leg the second.
    leg[1] = CREW;
    let leg: Leg = postcard::from_bytes(&leg).unwrap();
    assert_eq!((*leg.path(), *leg.end()), (Path::Track, End::Crew));
    PlanLeg::published(ProcedureLeg { leg, point: None }, ProcedureKind::Approach)
}

#[test]
fn a_leg_that_cannot_be_flown_is_told_and_never_drawn() {
    let fix = |ident: &str, place| published(Code::Tf, ident, place, Given::default());
    let legs = [
        fix("ONE", at(270.0, 25.0)),
        without_way(at(270.0, 25.0)),
        fix("TWO", at(270.0, 5.0)),
        fix("THREE", at(90.0, 5.0)),
    ];
    let mut flier = before(legs.into(), 0);
    let unflown = |flier: &Flier| flier.suite.unflown_legs(&flier.suite.fms);
    // Nobody knows either where the leg behind it begins. The one after that begins at a place.
    assert_eq!(unflown(&flier), [1, 2]);
    let lines = drawn(&flier);
    let numbers: Vec<_> = lines.iter().map(|line| line.index).collect();
    assert_eq!(numbers, [Some(0), Some(1), Some(2), Some(3)]);
    for line in &lines {
        assert_eq!(line.is_unflown, line.pieces.is_empty(), "{line:?}");
        assert_eq!(line.is_unflown, line.strokes.is_empty(), "{line:?}");
    }
    // Activated, it begins where the aircraft is: here at that very place.
    (flier.at, flier.tas_kt) = (at(270.0, 25.0), 0.0);
    flier.fly(0.1);
    flier
        .ask(at_navigator(PlanCommand::ActivateLeg(1)))
        .unwrap();
    flier.fly(0.1);
    assert_eq!(unflown(&flier), [1, 2]);
    let lines = drawn(&flier);
    let active = lines.iter().find(|line| line.is_active).unwrap();
    assert!(active.is_unflown && active.pieces.is_empty(), "{active:?}");
    assert_eq!(flier.suite.fms.guidance, None);
}

#[test]
fn a_leg_that_waits_for_a_position_is_not_told_as_one_that_cannot_be_flown() {
    let legs = [published(
        Code::Tf,
        "ONE",
        at(270.0, 25.0),
        Given::default(),
    )];
    let mut flier = before(legs.into(), 0);
    flier.suite.fms.navigator.flown.flown = None;
    assert!(flier.suite.unflown_legs(&flier.suite.fms).is_empty());
    flier.suite.flight.last_fix = None;
    assert!(flier.suite.unflown_legs(&flier.suite.fms).is_empty());
}

#[test]
fn a_place_on_a_line_is_found_from_its_end() {
    let mut flier = Flier::at(300.0, 20.0, 120.0);
    flier.world = World::coded();
    let approach = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: Some("NORTH".to_owned()),
        activate: true,
    };
    flier.ask(at_navigator(approach)).unwrap();
    flier.fly(0.1);
    let lines = drawn(&flier);
    let arc = lines.iter().find(|line| line.index == Some(1)).unwrap();
    let whole_nm = arc.length_nm();
    // Along the arc, twelve miles from the field, the course is square to the way there.
    for to_go_nm in [2.0, 4.0, 6.0] {
        let place = arc.before_end(to_go_nm).unwrap();
        assert!((place.at.distance_nm(at(0.0, 0.0)) - 12.0).abs() < 0.01);
        let inward_deg = place.at.course_deg(at(0.0, 0.0));
        assert!(wrap_180(place.course_deg - inward_deg - 90.0).abs() < 0.1);
    }
    let end = arc.before_end(0.0).unwrap();
    assert!(is_near(end.at, arc.pieces.last().unwrap().end()));
    assert!(arc.before_end(whole_nm - 0.01).is_some());
    assert!(arc.before_end(whole_nm + 0.01).is_none());
}
