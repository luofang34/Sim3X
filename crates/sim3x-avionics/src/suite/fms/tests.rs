use super::{LegKind, PlanCommand, PlanEdit, PlanSource, PointOrigin};
use crate::command::Command;
use crate::demo::{Flier, World, point};
use crate::navdata::PointKind;
use crate::refusal::Refusal;
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

mod along_track;
mod annunciated;
mod another_approach;
mod card;
mod drawn;
mod final_path;
mod holds;
mod legs;
mod lines;
mod listed;
mod memory;
mod parallel;
mod passed;
mod procedures;
mod reckoning;
mod rejoining;
mod scale;
mod sequencing;
mod service;
mod sharing;
pub(in crate::suite) mod steering;
mod strokes;
mod turning;
mod waiting;

fn insert(flier: &mut Flier, ident: &str, course: f64, nm: f64) {
    let point = point(ident, PointKind::Fix, course, nm);
    flier.send(Command::Plan(PlanCommand::Edit(PlanEdit::Insert(
        usize::MAX,
        Box::new(point),
    ))));
}

fn idents(flier: &Flier) -> Vec<String> {
    let points = flier.suite.fms.plan.legs.iter();
    points.map(|p| p.ident().to_owned()).collect()
}

fn insert_airport(flier: &mut Flier) {
    let point = point("KTST", PointKind::Airport, 0.0, 0.0);
    let insert = PlanEdit::Insert(usize::MAX, Box::new(point));
    flier.send(Command::Plan(PlanCommand::Edit(insert)));
}

/// A plan along the parallel of the airport, flown toward the east.
fn eastbound() -> Flier {
    let mut flier = Flier::at(270.0, 34.0, 90.0);
    for (ident, nm) in [("ALPHA", 35.0), ("BRAVO", 30.0), ("CHARL", 20.0)] {
        insert(&mut flier, ident, 270.0, nm);
    }
    flier.fly(0.1);
    flier
}

#[test]
fn a_leg_gives_way_to_the_next() {
    let mut flier = eastbound();
    assert_eq!(flier.suite.fms.active_index(), Some(1));
    assert!(flier.fly_until(200.0, |f| f.suite.fms.active_index() == Some(2)));
    let guidance = flier.suite.fms.guidance;
    let distance = guidance.and_then(|g| g.distance_nm).unwrap();
    assert!((distance - 10.0).abs() < 0.5, "{distance}");
}

#[test]
fn the_active_leg_survives_an_edit() {
    let mut flier = eastbound();
    flier.send(Command::Plan(PlanCommand::Edit(PlanEdit::Insert(
        0,
        Box::new(point("FIRST", PointKind::Fix, 270.0, 50.0)),
    ))));
    assert_eq!(idents(&flier), ["FIRST", "ALPHA", "BRAVO", "CHARL"]);
    assert_eq!(flier.suite.fms.active_index(), Some(2));
    flier.send(Command::Plan(PlanCommand::Edit(PlanEdit::Remove(1))));
    assert_eq!(flier.suite.fms.active_index(), Some(1));
}

/// The external navigator goes back to the leg the aircraft is nearest to (navigator's guide,
/// "Removing a Direct-To Course"), and the display's own receiver to the one that ends there.
#[test]
fn a_direct_course_that_is_left_leads_back_to_the_plan() {
    for (source, nearest) in [(PlanSource::Navigator, 1), (PlanSource::Internal, 2)] {
        let mut flier = eastbound();
        flier.send(Command::Plan(PlanCommand::Source(source)));
        let charl = flier.suite.fms.plan.legs[2].point().unwrap().clone();
        flier.send(Command::Plan(PlanCommand::DirectTo(Box::new(charl), None)));
        let leg = flier.suite.fms.leg.clone().unwrap();
        assert_eq!(leg.kind, LegKind::DirectToPlan(2));
        flier.send(Command::Plan(PlanCommand::CancelDirect));
        let leg = flier.suite.fms.leg.clone().unwrap();
        assert_eq!(leg.kind, LegKind::Plan(nearest), "{source:?}");
    }
}

/// A missed approach is flown when the crew chooses it, however near it is.
#[test]
fn a_direct_course_is_not_left_for_a_missed_approach() {
    let mut flier = Flier::at(0.0, 3.0, 90.0);
    flier.world = World::coded();
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: Some("INTER".to_owned()),
        activate: true,
    };
    flier.send(Command::Plan(load));
    let missed = |flier: &Flier| flier.suite.fms.on_missed();
    flier.send(Command::Plan(PlanCommand::CancelDirect));
    assert!(!missed(&flier));
    let legs = &flier.suite.fms.plan.legs;
    let last = legs.iter().rposition(|leg| !leg.is_hold()).unwrap();
    flier.send(Command::Plan(PlanCommand::ActivateLeg(last)));
    assert!(missed(&flier));
}

#[test]
fn direct_to_on_a_course_starts_on_that_course() {
    let mut flier = eastbound();
    let target = point("KTST", PointKind::Airport, 0.0, 0.0);
    let direct = PlanCommand::DirectTo(Box::new(target), Some(131.0));
    flier.send(Command::Plan(direct));
    flier.fly(0.1);
    let guidance = flier.suite.fms.guidance.unwrap();
    // 131 magnetic with eleven degrees of west variation is 120 true.
    assert!((guidance.shown_deg - 120.0).abs() < 0.5, "{guidance:?}");
    assert!(guidance.across_nm.unwrap().abs() > 5.0);
}

#[test]
fn an_airway_brings_its_points() {
    let mut flier = eastbound();
    let airway = |exit: &str| {
        Command::Plan(PlanCommand::Edit(PlanEdit::InsertAirway {
            index: 2,
            route: "V1".to_owned(),
            exit: exit.to_owned(),
        }))
    };
    flier.send(airway("NOWHERE"));
    assert_eq!(
        flier.suite.alerts.messages[0].text,
        "Airway does not join those waypoints"
    );
    flier.send(airway("TSV"));
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "BRAVO", "TSV"]);
    let origin = &flier.suite.fms.plan.legs[4].origin;
    assert_eq!(*origin, PointOrigin::Airway("V1".to_owned()));
}

#[test]
fn a_held_course_stops_the_sequence_and_the_plan_goes_on_after_it() {
    let mut flier = eastbound();
    flier.send(Command::Plan(PlanCommand::Obs(Some(101.0))));
    flier.fly(300.0);
    assert_eq!(flier.suite.fms.active_index(), Some(1));
    assert_eq!(flier.suite.fms.phase_label(), "OBS");
    assert!(!flier.suite.fms.guidance.unwrap().to);
    flier.send(Command::Plan(PlanCommand::Obs(None)));
    flier.fly(1.0);
    assert_eq!(flier.suite.fms.active_index(), Some(2));
}

#[test]
fn a_released_course_stays_the_course_of_the_leg() {
    let mut flier = eastbound();
    // 71 magnetic with eleven degrees of west variation is 60 true.
    flier.send(Command::Plan(PlanCommand::Obs(Some(71.0))));
    flier.fly(1.0);
    let held = flier.suite.fms.guidance.unwrap();
    flier.send(Command::Plan(PlanCommand::Obs(None)));
    flier.fly(0.1);
    let fms = &flier.suite.fms;
    let now = fms.guidance.unwrap();
    assert_eq!((fms.obs_deg(), fms.phase_label()), (None, "ENR"));
    assert_eq!(fms.active_index(), Some(1));
    assert!((now.shown_deg - 60.0).abs() < 0.5, "{now:?}");
    assert!(
        (now.across_nm.unwrap() - held.across_nm.unwrap()).abs() < 0.05,
        "{now:?}"
    );
    // The line on the map is that of the leg, which ends at the same point.
    let leg = fms.leg.clone().unwrap();
    assert!((leg.from.unwrap().course_deg(leg.to.place().unwrap()) - 60.0).abs() < 0.5);
    // The plan goes on behind the point.
    assert!(flier.fly_until(300.0, |f| f.suite.fms.active_index() == Some(2)));
}

#[test]
fn a_course_is_held_only_through_a_point() {
    let mut flier = Flier::at(270.0, 34.0, 90.0);
    let hold = Command::Plan(PlanCommand::Obs(Some(71.0)));
    assert_eq!(flier.ask(hold), Err(Refusal::NoReference));
    assert_eq!(flier.suite.fms.obs_deg(), None);
}

#[test]
fn distances_add_up_along_the_plan() {
    let flier = eastbound();
    let fms = &flier.suite.fms;
    let along = fms.cumulative(100.0, &[]);
    let last = along.last().unwrap().unwrap();
    assert!((last.0 - 14.0).abs() < 0.2, "{last:?}");
    assert!((last.1.unwrap() - last.0 * 36.0).abs() < 1.0);
    // Past a leg that cannot be flown nobody knows how far it is.
    let active = fms.active_index().unwrap();
    for at in 0..along.len() {
        let mut known = along.clone();
        known[at..].fill(None);
        assert_eq!(fms.cumulative(100.0, &[active + at]), known);
    }
    let behind: Vec<usize> = (0..active).collect();
    assert_eq!(fms.cumulative(100.0, &behind), along);
}
