//! Waypoints at a distance along the plan from another: navigator's guide, "Along Track Offsets".

use super::parallel::{along_procedure, with_arrival};
use super::steering::plan;
use super::{eastbound, idents, insert};
use crate::demo::{FIELD, Flier};
use crate::navdata::ProcedureKind;
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::fms::{PlanCommand, PlanEdit, PlanSource, PointOrigin};
use alloc::format;

fn add(flier: &mut Flier, index: usize, nm: i16) -> Result<(), Refusal> {
    let along = PlanEdit::AlongTrack(index, nm);
    flier.ask(plan(PlanCommand::Edit(along)))
}

/// How far west of the airport the waypoint at `index` lies, nautical miles.
fn west_nm(flier: &Flier, index: usize) -> f64 {
    let at = flier.suite.fms.plan.legs[index].place().unwrap();
    assert!(at.about(FIELD, 270.0).across_nm.abs() < 0.01);
    at.distance_nm(FIELD)
}

#[test]
fn a_waypoint_lies_along_the_plan_from_another() {
    // ALPHA, BRAVO and CHARL lie 35, 30 and 20 miles west.
    let mut flier = eastbound();
    add(&mut flier, 2, -3).unwrap();
    add(&mut flier, 1, 4).unwrap();
    let all = ["ALPHA", "BRAVO", "BRAVO+4", "CHARL-3", "CHARL"];
    assert_eq!(idents(&flier), all);
    let legs = &flier.suite.fms.plan.legs;
    let is_one = [0, 1, 2, 3, 4].map(|place| legs[place].is_along_track());
    assert_eq!(is_one, [false, false, true, true, false]);
    let name = |place: usize| legs[place].ends_at().unwrap().name;
    assert_eq!(name(2).as_str(), "4.0 NM After BRAVO");
    assert_eq!(name(3).as_str(), "3.0 NM Before CHARL");
    assert!((west_nm(&flier, 2) - 26.0).abs() < 0.01);
    assert!((west_nm(&flier, 3) - 23.0).abs() < 0.01);
    // It stays there when the other one goes.
    flier
        .ask(plan(PlanCommand::Edit(PlanEdit::Remove(1))))
        .unwrap();
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO+4", "CHARL-3", "CHARL"]);
    assert!((west_nm(&flier, 1) - 26.0).abs() < 0.01);
}

/// The plan leads straight to the point at which an arrival begins.
#[test]
fn a_waypoint_lies_on_the_way_to_an_arrival() {
    let mut flier = along_procedure(with_arrival(), "WEST1", None);
    let before = idents(&flier);
    assert_eq!(before[2..], ["DELTA", "ECHOO"]);
    add(&mut flier, 2, -3).unwrap();
    add(&mut flier, 1, 4).unwrap();
    let after = idents(&flier);
    assert_eq!(after[2], format!("{}+4", before[1]));
    assert_eq!(after[3..], ["DELTA-3", "DELTA", "ECHOO"]);
    assert!((west_nm(&flier, 2) - 26.0).abs() < 0.01);
    assert!((west_nm(&flier, 3) - 21.0).abs() < 0.01);
    // The arrival is still loaded as it was.
    let arrival = |flier: &Flier| flier.suite.fms.plan.legs.last().unwrap().origin.clone();
    let is_of_it = |origin| matches!(origin, PointOrigin::Procedure(ProcedureKind::Arrival));
    assert!(is_of_it(arrival(&flier)));
}

/// One that only looks like it in its identifier is a waypoint as every other.
#[test]
fn a_waypoint_is_known_by_its_name_too() {
    let mut flier = eastbound();
    insert(&mut flier, "CHARL-3", 270.0, 17.0);
    let last = flier.suite.fms.plan.legs.last().unwrap();
    assert_eq!(last.ident(), "CHARL-3");
    assert!(!last.is_along_track());
}

/// The aircraft is a mile behind ALPHA on the way to BRAVO.
#[test]
fn one_ahead_on_the_leg_that_is_flown_is_flown_to_first() {
    let mut flier = eastbound();
    let flown = |flier: &Flier| {
        let fms = &flier.suite.fms;
        (fms.active_index().unwrap(), fms.plan.legs.len())
    };
    add(&mut flier, 1, -2).unwrap();
    assert_eq!(flown(&flier), (1, 4));
    flier.fly(0.1);
    let to_nm = flier.suite.fms.guidance.unwrap().distance_nm.unwrap();
    assert!((to_nm - 2.0).abs() < 0.05, "{to_nm}");
    let second = |f: &Flier| f.suite.fms.active_index() == Some(2);
    assert!(flier.fly_until(90.0, second));
    // One that is behind is not.
    add(&mut flier, 2, -1).unwrap();
    let behind = eastbound();
    let mut flier = behind;
    flier.at = FIELD.moved(270.0, 31.0);
    flier.fly(0.1);
    add(&mut flier, 1, -2).unwrap();
    assert_eq!(flown(&flier), (2, 4));
    assert_eq!(flier.suite.fms.plan.legs[2].ident(), "BRAVO");
}

#[test]
fn what_lies_on_no_leg_beside_the_waypoint_is_refused() {
    let mut flier = eastbound();
    let far = Err(Refusal::ValueOutOfRange);
    for (index, nm) in [(1, 0), (1, 10), (1, -5), (1, 201), (2, -11)] {
        assert_eq!(add(&mut flier, index, nm), far, "{index} {nm}");
    }
    // Before the first there is no leg, nor is there one behind the last.
    let nowhere = Err(Refusal::NoSuchWaypoint);
    for (index, nm) in [(0, -1), (2, 1), (7, 1)] {
        assert_eq!(add(&mut flier, index, nm), nowhere, "{index} {nm}");
    }
    insert(&mut flier, "DELTA", 0.0, 10.0);
    add(&mut flier, 2, 1).unwrap();
    flier
        .ask(plan(PlanCommand::Source(PlanSource::Internal)))
        .unwrap();
    let only = Err(PlanRefusal::NavigatorOnly.into());
    assert_eq!(add(&mut flier, 1, 1), only);
}

/// 190-01004-03 Rev. P, sec. 4.3.2. The aircraft flies to the first of the two.
#[test]
fn a_plan_that_is_turned_round_has_none_any_more() {
    let mut flier = eastbound();
    add(&mut flier, 2, -3).unwrap();
    add(&mut flier, 1, -2).unwrap();
    assert_eq!(flier.suite.fms.active_index(), Some(1));
    let invert = PlanCommand::Edit(PlanEdit::Invert);
    flier.ask(plan(invert)).unwrap();
    assert_eq!(idents(&flier), ["CHARL", "BRAVO", "ALPHA"]);
    assert_eq!(flier.suite.fms.active_index(), Some(2), "back to ALPHA");
}
