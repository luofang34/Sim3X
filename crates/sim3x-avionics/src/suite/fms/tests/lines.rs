//! The line of the plan through its turns, and what a change of the plan does to it.

use super::insert;
use super::steering::{at_navigator, plan};
use crate::command::Command;
use crate::demo::{Flier, STEP_S, point};
use crate::earth::wrap_180;
use crate::navdata::{FixRole, PointKind, ProcedureKind, ProcedureLeg};
use crate::suite::fms::{
    GpsGuidance, PlanCommand, PlanEdit, PlanLeg, PlanSource, Transition, UserCommand,
};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;

/// Toward the east, four miles before a turn to the north or the south.
fn before_turn(north: bool) -> Flier {
    let mut flier = Flier::at(270.0, 14.0, 90.0);
    insert(&mut flier, "FIRST", 270.0, 25.0);
    insert(&mut flier, "TURN", 270.0, 10.0);
    let bearing = if north { 315.0 } else { 225.0 };
    insert(&mut flier, "NEXT", bearing, 14.0);
    flier.fly(0.1);
    flier
}

fn way(flier: &Flier) -> GpsGuidance {
    flier.suite.fms.guidance.unwrap()
}

fn is_turning(flier: &Flier) -> bool {
    wrap_180(way(flier).course_deg - way(flier).shown_deg).abs() > 0.5
}

#[test]
fn the_course_to_steer_is_that_of_the_next_leg_from_the_beginning_of_the_turn() {
    let mut flier = before_turn(false);
    assert!(flier.fly_until(300.0, is_turning));
    assert_eq!(flier.suite.fms.active_index(), Some(1));
    let next = way(&flier).shown_deg;
    assert!((next - 180.0).abs() < 1.0, "{next}");
    // The line itself still leads east there.
    assert!((way(&flier).course_deg - 90.0).abs() < 2.0);
    assert!(way(&flier).bend_nm.unwrap() > 0.5);
    let half = flier.fly_until(100.0, |f| f.suite.fms.active_index() == Some(2));
    assert!(half);
    let off = wrap_180(way(&flier).shown_deg - next);
    assert!(off.abs() < 0.01, "{off}");
}

#[test]
fn a_change_elsewhere_in_the_plan_leaves_the_line_under_the_aircraft() {
    let far = Box::new(point("FAR", PointKind::Fix, 200.0, 40.0));
    let edits = [
        PlanEdit::Insert(usize::MAX, far.clone()),
        PlanEdit::Insert(0, far),
        PlanEdit::Remove(0),
    ];
    for index in [1, 2] {
        for edit in &edits {
            let mut flier = before_turn(false);
            let there = |f: &Flier| is_turning(f) && f.suite.fms.active_index() == Some(index);
            assert!(flier.fly_until(300.0, there));
            let before = way(&flier);
            let ask = at_navigator(PlanCommand::Edit(edit.clone()));
            flier.ask(ask).unwrap();
            flier.fly(STEP_S);
            let after = way(&flier);
            assert!(is_turning(&flier), "{index} {edit:?}");
            let moved = after.across_nm.unwrap() - before.across_nm.unwrap();
            assert!(moved.abs() < 0.003, "{index} {edit:?}: {moved}");
            let turned = wrap_180(after.course_deg - before.course_deg);
            assert!(turned.abs() < 0.5, "{index} {edit:?}: {turned}");
        }
    }
}

#[test]
fn the_turn_is_planned_again_when_the_leg_behind_it_changes() {
    for north in [false, true] {
        let mut flier = before_turn(north);
        let bearing = if north { 225.0 } else { 315.0 };
        let other = Box::new(point("OTHER", PointKind::Fix, bearing, 14.0));
        for edit in [PlanEdit::Insert(2, other), PlanEdit::Remove(3)] {
            flier.send(Command::Plan(PlanCommand::Edit(edit)));
        }
        assert!(flier.fly_until(300.0, |f| way(f).bend_nm.is_some()));
        assert_eq!(way(&flier).bend_nm.unwrap() > 0.0, north);
    }
}

#[test]
fn the_line_stays_whatever_stands_before_the_end_of_the_leg() {
    let bend = Box::new(point("BEND", PointKind::Fix, 280.0, 12.0));
    let edits = [
        PlanEdit::Insert(1, bend),
        PlanEdit::Remove(0),
        PlanEdit::Invert,
    ];
    for edit in edits {
        let mut flier = before_turn(false);
        flier.at = flier.at.moved(0.0, 0.3);
        flier.fly(STEP_S);
        let before = way(&flier);
        flier.send(Command::Plan(PlanCommand::Edit(edit.clone())));
        flier.fly(STEP_S);
        let fms = &flier.suite.fms;
        assert_eq!(fms.leg.as_ref().unwrap().to.ident(), "TURN");
        let moved = way(&flier).across_nm.unwrap() - before.across_nm.unwrap();
        assert!(moved.abs() < 0.001, "{edit:?}: {moved}");
    }
}

#[test]
fn a_leg_leads_to_the_new_place_of_the_waypoint_it_ends_at() {
    let mut flier = Flier::at(270.0, 14.0, 90.0);
    for (ident, nm) in [("FARM", 25.0), ("BARN", 10.0)] {
        let place = Box::new(point(ident, PointKind::User, 270.0, nm));
        let stored = PlanCommand::User(UserCommand::Store(place.clone()));
        flier.send(Command::Plan(stored));
        let put = PlanEdit::Insert(usize::MAX, place);
        flier.send(Command::Plan(PlanCommand::Edit(put)));
    }
    flier.fly(0.1);
    let place = Box::new(point("BARN", PointKind::User, 260.0, 10.0));
    let change = PlanCommand::User(UserCommand::Change("BARN".to_owned(), place));
    flier.send(Command::Plan(change));
    flier.fly(STEP_S);
    let points = &flier.suite.fms.plan.legs;
    let [from, to] = [0, 1].map(|index| points[index].place().unwrap());
    let place = flier.at.about(from, from.course_deg(to));
    let off = way(&flier).across_nm.unwrap() - place.across_nm;
    assert!(off.abs() < 0.01 && place.across_nm.abs() > 0.5, "{off}");
}

#[test]
fn the_missed_approach_point_is_flown_over_and_the_line_goes_straight_on() {
    let mut flier = before_turn(false);
    let points = &mut flier.suite.fms.navigator.flown.plan.legs;
    for (index, role) in [(1, FixRole::MissedApproachPoint), (2, FixRole::Missed)] {
        let point = points[index].point().unwrap().clone();
        points[index] = PlanLeg::published(ProcedureLeg::to(point, role), ProcedureKind::Approach);
    }
    let map = points[1].place().unwrap();
    flier
        .ask(at_navigator(PlanCommand::ActivateLeg(1)))
        .unwrap();
    assert!(flier.fly_until(300.0, |f| f.suite.fms.is_suspended()));
    let past = flier.at.distance_nm(map);
    assert!(past < 0.02, "{past}");
    flier.fly(60.0);
    let now = way(&flier);
    assert!(!now.to && now.bend_nm.is_none());
    assert!(now.across_nm.unwrap().abs() < 0.02, "{now:?}");
    assert!((now.course_deg - 90.0).abs() < 0.5, "{}", now.course_deg);
}

#[test]
fn a_missed_approach_that_is_its_hold_alone_can_be_flown() {
    for role in [FixRole::Missed, FixRole::MissedHold] {
        let mut flier = before_turn(false);
        let points = &mut flier.suite.fms.navigator.flown.plan.legs;
        for (index, role) in [(1, FixRole::MissedApproachPoint), (2, role)] {
            let point = points[index].point().unwrap().clone();
            let to = ProcedureLeg::to(point, role);
            points[index] = PlanLeg::published(to, ProcedureKind::Approach);
        }
        let to_point = at_navigator(PlanCommand::ActivateLeg(1));
        flier.ask(to_point).unwrap();
        flier.fly(STEP_S);
        assert!(!flier.suite.fms.on_missed(), "{role:?}");
        flier
            .ask(at_navigator(PlanCommand::MissedApproach))
            .unwrap();
        // From its point on, to which the approach is flown first.
        let on_missed = |flier: &Flier| flier.suite.fms.on_missed();
        assert!(flier.fly_until(600.0, on_missed), "{role:?}");
    }
}

#[test]
fn the_plan_of_the_display_is_straight_from_point_to_point() {
    // Half a mile beside the first leg the aircraft passes the point farther off than it
    // was to turn before it.
    for beside_nm in [0.0, 0.5, -0.5] {
        let mut flier = before_turn(false);
        flier
            .ask(plan(PlanCommand::Source(PlanSource::Internal)))
            .unwrap();
        let transition = PlanCommand::SetTransition(Transition::Distance(0.1));
        flier.ask(plan(transition)).unwrap();
        flier.at = flier.at.moved(0.0, beside_nm);
        flier.fly(STEP_S);
        let points = &flier.suite.fms.plan.legs;
        let [from, to] = [1, 2].map(|index| points[index].place().unwrap());
        assert!(flier.fly_until(300.0, |f| f.suite.fms.active_index() == Some(2)));
        for _ in 0..20 {
            flier.fly(1.0);
            let here = flier.suite.sensed.gps.unwrap().at;
            let place = here.about(from, from.course_deg(to));
            let now = way(&flier);
            assert_eq!(now.bend_nm, None, "{beside_nm}");
            let turned = wrap_180(now.course_deg - from.course_deg(to));
            assert!(turned.abs() < 0.1, "{beside_nm}: {turned}");
            let off = now.across_nm.unwrap() - place.across_nm;
            assert!(off.abs() < 0.001, "{beside_nm}: {off}");
        }
    }
}

#[test]
fn a_point_under_the_aircraft_is_flown_straight_over() {
    let mut flier = Flier::at(270.0, 34.0, 90.0);
    let mut here = point("HERE", PointKind::Fix, 270.0, 34.0);
    here.at = flier.at;
    flier.send(Command::Plan(PlanCommand::DirectTo(Box::new(here), None)));
    for is_behind in [false, true] {
        flier.fly(STEP_S);
        let now = way(&flier);
        assert!((now.course_deg - 90.0).abs() < 0.1, "{now:?}");
        assert!(now.across_nm.unwrap().abs() < 0.001, "{now:?}");
        assert!(!is_behind || !now.to, "{now:?}");
        flier.fly(10.0);
    }
}
