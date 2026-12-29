//! Which leg is flown after a change that takes the active one out of the plan.

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use super::{eastbound, idents, insert, insert_airport};
use crate::command::Command;
use crate::demo::{Flier, Procedure, point};
use crate::navdata::{
    ApproachGuidance, FixRole, PointKind, ProcedureHead, ProcedureKind, ProcedureLeg,
};
use crate::suite::fms::{PlanCommand, PlanEdit, PlanSource};

/// A procedure over `names`, each two miles behind the one before.
fn procedure(kind: ProcedureKind, key: &str, names: &[&str]) -> Procedure {
    let legs = names.iter().zip(1_u8..).map(|(name, at)| {
        let place = point(name, PointKind::Fix, 45.0, 2.0 * f64::from(at));
        ProcedureLeg::to(place, FixRole::Enroute)
    });
    Procedure {
        airport: "KTST".to_owned(),
        head: ProcedureHead {
            key: key.to_owned(),
            title: key.to_owned(),
            kind,
            runway: None,
            guidance: ApproachGuidance::Visual,
            also: Vec::new(),
            transitions: Vec::new(),
        },
        ways: vec![(None, legs.collect())],
    }
}

fn load(flier: &mut Flier, key: &str) {
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: None,
        activate: false,
    };
    flier.ask(Command::Plan(load)).unwrap();
}

fn activate(flier: &mut Flier, index: usize) {
    let leg = PlanCommand::ActivateLeg(index);
    flier.ask(Command::Plan(leg)).unwrap();
}

fn edit(flier: &mut Flier, edit: PlanEdit) {
    let edit = PlanCommand::Edit(edit);
    flier.ask(Command::Plan(edit)).unwrap();
}

/// The place and the name of the active leg.
fn flown(flier: &Flier) -> Option<(usize, &str)> {
    let fms = &flier.suite.fms;
    let index = fms.active_index()?;
    Some((index, fms.leg.as_ref()?.to.ident()))
}

/// Away from the airport over `old`, on the leg at `active`, with a departure over `new` to
/// load.
fn departing(old: &[&str], new: &[&str], active: usize) -> Flier {
    let mut flier = Flier::at(45.0, 1.0, 45.0);
    let of = |key, names| procedure(ProcedureKind::Departure, key, names);
    flier.world.procedures = vec![of("OLD", old), of("NEW", new)];
    insert_airport(&mut flier);
    insert(&mut flier, "FARAW", 45.0, 40.0);
    insert(&mut flier, "FARTH", 45.0, 60.0);
    load(&mut flier, "OLD");
    activate(&mut flier, active);
    flier
}

#[test]
fn a_longer_departure_without_the_fix_is_begun_at_its_first() {
    let new = ["NEWA", "NEWB", "NEWC", "NEWD"];
    let mut flier = departing(&["OLDA", "OLDB"], &new, 2);
    assert_eq!(flown(&flier), Some((2, "OLDB")));
    load(&mut flier, "NEW");
    assert_eq!(flown(&flier), Some((1, "NEWA")));
}

#[test]
fn a_shorter_departure_is_not_passed_over() {
    let mut flier = departing(&["OLDA", "OLDB", "OLDC"], &["NEWA"], 3);
    load(&mut flier, "NEW");
    assert_eq!(idents(&flier), ["KTST", "NEWA", "FARAW", "FARTH"]);
    assert_eq!(flown(&flier), Some((1, "NEWA")));
}

#[test]
fn a_departure_with_the_same_fix_goes_on_to_it() {
    let mut flier = departing(&["OLDA", "SAME"], &["NEWA", "NEWB", "NEWC", "SAME"], 2);
    let from = flier.suite.fms.leg.clone().unwrap().from;
    // The one of the new departure stands elsewhere, but it is the same fix.
    load(&mut flier, "NEW");
    assert_eq!(flown(&flier), Some((4, "SAME")));
    assert_eq!(flier.suite.fms.leg.clone().unwrap().from, from);
}

#[test]
fn a_plan_that_is_shorter_than_the_old_place_goes_on() {
    let mut flier = eastbound();
    let short = procedure(ProcedureKind::Approach, "SHORT", &["NEARR"]);
    flier.world.procedures = vec![short];
    load(&mut flier, "R09");
    activate(&mut flier, 5);
    assert_eq!(flown(&flier), Some((5, "RW09")));
    load(&mut flier, "SHORT");
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "NEARR"]);
    assert_eq!(flown(&flier), Some((3, "NEARR")));
}

#[test]
fn a_point_that_stands_twice_leads_neither_back_nor_ahead() {
    for (active, wanted) in [(1, Some((1, "CHARL"))), (3, Some((3, "DELTA")))] {
        let mut flier = eastbound();
        insert(&mut flier, "BRAVO", 270.0, 30.0);
        insert(&mut flier, "DELTA", 270.0, 10.0);
        activate(&mut flier, active);
        edit(&mut flier, PlanEdit::Remove(active));
        assert_eq!(flown(&flier), wanted);
    }
}

#[test]
fn a_point_of_the_crew_does_not_stand_in_for_one_of_a_departure() {
    let mut flier = departing(&["SAME", "OLDB"], &["NEWA"], 1);
    insert(&mut flier, "SAME", 45.0, 2.0);
    assert_eq!(flown(&flier), Some((1, "SAME")));
    edit(
        &mut flier,
        PlanEdit::RemoveProcedure(ProcedureKind::Departure),
    );
    assert_eq!(idents(&flier), ["KTST", "FARAW", "FARTH", "SAME"]);
    assert_eq!(flown(&flier), Some((1, "FARAW")));
    // Nor in another plan.
    let mut other = Flier::at(45.0, 1.0, 45.0);
    insert_airport(&mut other);
    for (name, nm) in [("FARAW", 40.0), ("SAME", 2.0), ("HOMEE", 1.0)] {
        insert(&mut other, name, 45.0, nm);
    }
    let mut flier = departing(&["SAME", "OLDB"], &["NEWA"], 1);
    let plan = Box::new(other.suite.fms.plan.clone());
    let replace = PlanCommand::Replace(plan);
    flier.ask(Command::Plan(replace)).unwrap();
    assert_eq!(flown(&flier), Some((1, "FARAW")));
}

#[test]
fn behind_the_last_leg_nothing_is_flown() {
    let mut flier = eastbound();
    insert(&mut flier, "DELTA", 270.0, 10.0);
    activate(&mut flier, 3);
    edit(&mut flier, PlanEdit::Remove(3));
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL"]);
    assert_eq!(flown(&flier), None, "it does not turn back");
    // Neither does it when what is behind it changes.
    edit(&mut flier, PlanEdit::Remove(0));
    assert_eq!(flown(&flier), None);
}

#[test]
fn a_new_destination_in_the_middle_of_the_last_leg_is_flown_to() {
    for source in [PlanSource::Navigator, PlanSource::Internal] {
        let mut flier = eastbound();
        flier.send(Command::Plan(PlanCommand::Source(source)));
        activate(&mut flier, 2);
        flier.fly(150.0);
        assert_eq!(flown(&flier), Some((2, "CHARL")));
        edit(&mut flier, PlanEdit::Remove(2));
        flier.fly(1.0);
        assert_eq!(flown(&flier), None);
        insert(&mut flier, "OTHER", 0.0, 15.0);
        flier.fly(1.0);
        assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "OTHER"]);
        assert_eq!(flown(&flier), Some((2, "OTHER")));
        // Another one behind it leaves it the active one.
        insert(&mut flier, "LATER", 0.0, 25.0);
        assert_eq!(flown(&flier), Some((2, "OTHER")));
    }
}

/// The display sends its plan to the navigator, which flies a leg of its own.
#[test]
fn the_navigator_does_not_turn_back_either() {
    let mut flier = eastbound();
    activate(&mut flier, 2);
    let own = PlanCommand::Source(PlanSource::Internal);
    flier.send(Command::Plan(own));
    activate(&mut flier, 2);
    let theirs = |flier: &Flier| flier.suite.fms.navigator.flown.active_index();
    assert_eq!(theirs(&flier), Some(2));
    edit(&mut flier, PlanEdit::Remove(2));
    assert_eq!((flown(&flier), theirs(&flier)), (None, None));
    insert(&mut flier, "OTHER", 0.0, 15.0);
    assert_eq!(flown(&flier), Some((2, "OTHER")));
    assert_eq!(theirs(&flier), Some(2));
}

#[test]
fn a_moved_leg_stays_the_one_that_is_flown() {
    let mut flier = eastbound();
    edit(&mut flier, PlanEdit::Move(1, 2));
    assert_eq!(idents(&flier), ["ALPHA", "CHARL", "BRAVO"]);
    assert_eq!(flown(&flier), Some((2, "BRAVO")));
}

#[test]
fn another_plan_is_begun_like_a_new_one() {
    let mut flier = eastbound();
    activate(&mut flier, 2);
    // Home again over other points: of the old ones only the first is in it, at its end.
    let mut other = Flier::at(270.0, 34.0, 90.0);
    for (name, nm) in [("XRAYY", 5.0), ("YANKE", 10.0), ("ALPHA", 35.0)] {
        insert(&mut other, name, 270.0, nm);
    }
    let plan = Box::new(other.suite.fms.plan.clone());
    let replace = PlanCommand::Replace(plan);
    flier.ask(Command::Plan(replace)).unwrap();
    assert_eq!(flown(&flier), Some((1, "YANKE")));
}

#[test]
fn a_point_that_was_flown_and_stays_is_not_flown_again() {
    let mut flier = departing(&["OLDA", "OLDB"], &["NEWA"], 1);
    let extra = Box::new(point("EXTRA", PointKind::Fix, 45.0, 3.0));
    edit(&mut flier, PlanEdit::Insert(2, extra));
    activate(&mut flier, 3);
    assert_eq!(flown(&flier), Some((3, "OLDB")));
    edit(
        &mut flier,
        PlanEdit::RemoveProcedure(ProcedureKind::Departure),
    );
    assert_eq!(idents(&flier), ["KTST", "EXTRA", "FARAW", "FARTH"]);
    assert_eq!(flown(&flier), Some((2, "FARAW")));
}

/// Of a plan that comes to a point twice, there and back, the way to it leads on from the next of
/// the two (navigator's guide, "Direct-To": the plan goes on from the waypoint).
#[test]
fn a_direct_course_to_a_point_of_a_round_trip_goes_on_from_the_next_time_there() {
    let mut flier = eastbound();
    insert(&mut flier, "BRAVO", 270.0, 30.0);
    insert(&mut flier, "ALPHA", 270.0, 35.0);
    let direct = |flier: &mut Flier, index: usize| {
        let to = flier.suite.fms.plan.legs[index].ends_at();
        let to = PlanCommand::DirectTo(Box::new(to.unwrap().clone()), None);
        flier.ask(Command::Plan(to)).unwrap();
    };
    activate(&mut flier, 2);
    direct(&mut flier, 0);
    assert_eq!(flown(&flier), Some((4, "ALPHA")));
    direct(&mut flier, 2);
    assert_eq!(flown(&flier), Some((2, "CHARL")), "it is there once");
    direct(&mut flier, 1);
    assert_eq!(flown(&flier), Some((3, "BRAVO")));
    assert!(flier.fly_until(400.0, |f| flown(f) == Some((4, "ALPHA"))));
}
