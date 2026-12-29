//! Another approach is loaded while the missed approach of the first one is flown.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::steering::at_navigator;
use super::{idents, insert_airport};
use crate::command::Command;
use crate::demo::{Flier, World};
use crate::navdata::{FixRole, ProcedureKind};
use crate::suite::afcs::AfcsKey;
use crate::suite::fms::{LegKind, PlanCommand};

fn load(flier: &mut Flier, key: &str, activate: bool) {
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: Some("INTER".to_owned()),
        activate,
    };
    flier.ask(at_navigator(load)).unwrap();
}

/// Makes the last leg with a `role` the active one, and returns its place.
fn fly(flier: &mut Flier, role: FixRole) -> usize {
    let legs = &flier.suite.fms.plan.legs;
    let place = legs.iter().rposition(|leg| leg.role() == role).unwrap();
    let leg = PlanCommand::ActivateLeg(place);
    flier.ask(at_navigator(leg)).unwrap();
    flier.fly(0.1);
    place
}

/// The roles of the plan's legs from its first one of an approach on.
fn missed(flier: &Flier) -> Vec<bool> {
    let legs = flier.suite.fms.plan.legs.iter();
    legs.map(|leg| leg.role().is_missed()).collect()
}

/// On the last leg but one of the missed approach of one approach, abeam of the airport.
fn climbing_out() -> Flier {
    let mut flier = Flier::at(0.0, 3.0, 90.0);
    flier.world = World::coded();
    flier.altitude_ft = 1_500.0;
    insert_airport(&mut flier);
    load(&mut flier, "I09Y", true);
    let last = fly(&mut flier, FixRole::Missed);
    let before = PlanCommand::ActivateLeg(last - 1);
    flier.ask(at_navigator(before)).unwrap();
    flier.fly(0.1);
    assert!(flier.suite.fms.on_missed());
    flier
}

/// Navigator's guide, "Selecting an Approach".
#[test]
fn the_missed_approach_that_is_flown_stays_before_another_approach() {
    let mut flier = climbing_out();
    let (leg, way) = (flier.suite.fms.leg.clone(), missed(&flier));
    let begins = way.iter().position(|is_missed| *is_missed).unwrap();
    let old: Vec<String> = idents(&flier).split_off(begins);
    // The two missed approaches are the same, leg for leg.
    load(&mut flier, "R09Y", false);
    let fms = &flier.suite.fms;
    assert_eq!(fms.approach().unwrap().key, "R09Y");
    let flown = |leg: &crate::suite::fms::ActiveLeg| leg.to.clone();
    assert_eq!(fms.leg.as_ref().map(flown), leg.as_ref().map(flown));
    let row = missed(&flier);
    let first = row.iter().position(|is_missed| *is_missed).unwrap();
    let stay = &idents(&flier)[first..first + old.len()];
    assert_eq!(stay, &old[..]);
    assert!(!row[first + old.len()], "the new approach follows");
    let begin = flier.suite.fms.plan.begin_of(ProcedureKind::Approach);
    assert_eq!(begin, Some(first + old.len()));
    let active = flier.suite.fms.active_index().unwrap();
    assert_eq!(active, first + old.len() - 2);
    // Once more: nothing of the second one stays.
    let all = idents(&flier);
    load(&mut flier, "R09Y", false);
    assert_eq!(idents(&flier), all);
    assert_eq!(flier.suite.fms.active_index(), Some(active));
}

#[test]
fn the_new_approach_is_flown_from_its_own_beginning() {
    let mut flier = climbing_out();
    load(&mut flier, "R09Y", true);
    let fms = &flier.suite.fms;
    let kept = missed(&flier).iter().position(|is_missed| *is_missed);
    let LegKind::DirectToPlan(first) = fms.leg.as_ref().unwrap().kind else {
        panic!("it is flown direct to");
    };
    assert!(kept.unwrap() < first && !fms.on_missed());
    assert_eq!(fms.leg.as_ref().unwrap().to.ident(), "INTER");
    // On its way the old missed approach is of no use any more.
    load(&mut flier, "I09Y", false);
    let kept = missed(&flier).iter().position(|is_missed| *is_missed);
    let point = |leg: &crate::suite::fms::PlanLeg| leg.role() == FixRole::MissedApproachPoint;
    let point = flier.suite.fms.plan.legs.iter().position(point);
    assert!(kept > point);
}

/// Out of the hold of the first approach the plan leads to the second.
#[test]
fn the_flight_goes_on_from_the_missed_approach_to_the_new_one() {
    let mut flier = climbing_out();
    let hold = fly(&mut flier, FixRole::Missed);
    load(&mut flier, "R09Y", false);
    let there = flier.suite.fms.active_index().unwrap();
    assert!(flier.suite.fms.plan.legs[there].is_hold() && there <= hold);
    for key in [AfcsKey::Autopilot, AfcsKey::Navigation] {
        flier.ask(Command::Afcs(key)).unwrap();
    }
    let is_holding = |f: &Flier| f.suite.fms.is_holding();
    assert!(flier.fly_until(1_200.0, is_holding));
    flier.ask(at_navigator(PlanCommand::Resume)).unwrap();
    let is_on = |f: &Flier| f.suite.fms.active_index() == Some(there + 1);
    assert!(flier.fly_until(900.0, is_on));
    assert_eq!(flier.suite.fms.leg.as_ref().unwrap().to.ident(), "INTER");
}
