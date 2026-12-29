//! The plans in the navigator's own memory: 190-01004-03 Rev. P, sec. 4.3.1 and 4.3.7.

use super::steering::{at_navigator, silent};
use super::{eastbound, idents, insert, insert_airport};
use crate::command::Command;
use crate::demo::{Flier, point};
use crate::navdata::{AltitudeLimit, EmptyNavDb, PointKind, ProcedureKind};
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::beside::BuiltIn;
use crate::suite::fms::{Catalog, FlightPlan, PlanCommand, PlanEdit};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

fn names(catalog: &Catalog) -> Vec<String> {
    let plans = catalog.plans().iter();
    plans.map(|kept| kept.name()).collect()
}

fn edit(flier: &mut Flier, edit: PlanEdit) {
    flier.ask(at_navigator(PlanCommand::Edit(edit))).unwrap();
}

/// One through points on the parallel of the airport, so many of them.
fn long(points: usize) -> FlightPlan {
    let nm = |nth: usize| 1.0 + nth as f64;
    let points = (0..points).map(|nth| point("POINT", PointKind::Fix, 270.0, nm(nth)));
    FlightPlan::through(points)
}

/// A catalogue with the plan of `eastbound`, and the flier.
fn with_one() -> (Catalog, Flier) {
    let flier = eastbound();
    let mut catalog = Catalog::default();
    catalog.store(&flier.suite.fms.plan).unwrap();
    (catalog, flier)
}

#[test]
fn a_plan_is_called_by_its_ends_and_the_next_between_them_has_a_numeral() {
    let (mut catalog, mut flier) = with_one();
    assert_eq!(names(&catalog), ["ALPHA / CHARL"]);
    let again = catalog.store(&flier.suite.fms.plan);
    assert_eq!(again, Err(PlanRefusal::PlanExists.into()), "it is there");
    edit(&mut flier, PlanEdit::Remove(1));
    catalog.store(&flier.suite.fms.plan).unwrap();
    assert_eq!(names(&catalog), ["ALPHA / CHARL", "ALPHA / CHARL 2"]);
    assert_eq!(catalog.newest(), Some(1));
    // Their list is that of their names, whatever came first.
    insert(&mut flier, "BRAVO", 270.0, 10.0);
    catalog.store(&flier.suite.fms.plan).unwrap();
    assert_eq!(catalog.newest(), Some(0));
    // A copy is one more between its ends, and takes the first numeral that is free.
    let [bravo, first, second] = [0, 1, 2].map(|place| catalog.plans()[place].number());
    catalog.copy(second).unwrap();
    catalog.delete(first).unwrap();
    catalog.delete(first).unwrap_err();
    let left = ["ALPHA / BRAVO", "ALPHA / CHARL 2", "ALPHA / CHARL 3"];
    assert_eq!(names(&catalog), left);
    assert_eq!(catalog.newest(), Some(2));
    assert_eq!(catalog.plans()[2].plan(), catalog.plans()[1].plan());
    catalog.copy(bravo).unwrap();
    catalog.copy(second).unwrap();
    let all = [
        "ALPHA / BRAVO",
        "ALPHA / BRAVO 2",
        "ALPHA / CHARL",
        "ALPHA / CHARL 2",
        "ALPHA / CHARL 3",
    ];
    assert_eq!(names(&catalog), all);
    catalog.clear();
    assert_eq!((names(&catalog).len(), catalog.newest()), (0, None));
}

#[test]
fn it_holds_ninety_nine_plans_of_a_hundred_waypoints() {
    let mut catalog = Catalog::default();
    let nothing = catalog.store(&FlightPlan::default());
    assert_eq!(nothing, Err(Refusal::NoSuchPlan));
    let more = catalog.store(&long(101));
    assert_eq!(more, Err(PlanRefusal::PlanFull.into()));
    catalog.store(&long(100)).unwrap();
    let number = catalog.plans()[0].number();
    for _ in 1..99 {
        catalog.copy(number).unwrap();
    }
    assert_eq!(names(&catalog)[98], "POINT / POINT 99");
    assert_eq!(catalog.copy(number), Err(Refusal::MemoryFull));
    assert_eq!(catalog.store(&long(3)), Err(Refusal::MemoryFull));
    assert_eq!(catalog.takes(&long(3)), Err(Refusal::MemoryFull));
}

/// Altitudes go as well: sec. 4.3.3.2.
#[test]
fn what_is_for_one_flight_or_set_at_the_display_is_not_stored() {
    let (mut catalog, mut flier) = with_one();
    edit(
        &mut flier,
        PlanEdit::Limit(1, Some(AltitudeLimit::At(5_000.0))),
    );
    edit(&mut flier, PlanEdit::Name(Some("HOME".to_owned())));
    edit(&mut flier, PlanEdit::Speed(Some(120.0)));
    let again = catalog.store(&flier.suite.fms.plan);
    assert_eq!(again, Err(PlanRefusal::PlanExists.into()));
    let kept = catalog.plans()[0].plan();
    assert_eq!((&kept.name, kept.speed_kt), (&None, None));
    assert!(kept.legs.iter().all(|leg| leg.limit().is_none()));
}

fn fly(flier: &mut Flier, plan: FlightPlan) -> Result<(), Refusal> {
    let Flier { suite, world, .. } = flier;
    suite.fly_at_navigator_with(plan, world, &mut BuiltIn)
}

#[test]
fn a_plan_is_flown_from_its_beginning_either_way() {
    let (mut catalog, mut flier) = with_one();
    let number = catalog.plans()[0].number();
    edit(&mut flier, PlanEdit::Remove(0));
    flier.send(Command::Navigator(
        crate::suite::fms::NavigatorCommand::Plan(PlanCommand::ActivateLeg(1)),
    ));
    let plan = catalog.to_fly(number, false, &flier.world).unwrap();
    fly(&mut flier, plan).unwrap();
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL"]);
    let fms = &flier.suite.fms;
    assert_eq!(fms.active_index(), Some(1), "not to CHARL, as before");
    assert!(fms.guidance.is_some(), "at once");
    let plan = catalog.to_fly(number, true, &flier.world).unwrap();
    fly(&mut flier, plan).unwrap();
    assert_eq!(idents(&flier), ["CHARL", "BRAVO", "ALPHA"]);
    assert_eq!(names(&catalog), ["ALPHA / CHARL"], "it stays as it was");
    // One that ends with an approach is flown one way only, as the active one.
    insert_airport(&mut flier);
    load(&mut flier);
    catalog.clear();
    catalog.store(&flier.suite.fms.plan).unwrap();
    let number = catalog.plans()[0].number();
    let turned = catalog.to_fly(number, true, &flier.world);
    assert_eq!(turned.unwrap_err(), PlanRefusal::HasApproach.into());
}

#[test]
fn a_navigator_without_power_flies_none_and_the_crew_is_told() {
    let mut flier = eastbound();
    flier.navigator = silent;
    flier.fly(1.0);
    let plan = flier.suite.fms.navigator.flown.plan.clone();
    let off = PlanRefusal::NavigatorOff;
    assert_eq!(fly(&mut flier, plan), Err(off.into()));
    let mut told = flier.suite.alerts.messages.iter();
    assert!(told.any(|message| message.text == off.message()));
}

/// Loads the approach from the west at the navigator.
fn load(flier: &mut Flier) {
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: Some("ALPHA".to_owned()),
        activate: false,
    };
    flier.ask(at_navigator(load)).unwrap();
}

#[test]
fn the_procedures_of_its_plans_are_those_of_the_database_in_force() {
    let mut flier = eastbound();
    insert_airport(&mut flier);
    let mut catalog = Catalog::default();
    load(&mut flier);
    catalog.store(&flier.suite.fms.plan).unwrap();
    let was = catalog.clone();
    let flown = flier.suite.fms.navigator.flown.clone();
    assert!(!catalog.look_up_again(&flown, &flier.world));
    assert_eq!(catalog, was, "the airport stays before its approach");
    assert!(catalog.look_up_again(&flown, &EmptyNavDb));
    let plan = catalog.plans()[0].plan();
    assert!(plan.procedure(ProcedureKind::Approach).is_none());
    let points: Vec<_> = plan.points().map(|point| point.ident).collect();
    assert_eq!(points, ["ALPHA", "BRAVO", "CHARL", "KTST"]);
}

#[test]
fn a_waypoint_of_the_crew_that_moves_does_so_in_its_plans() {
    let mut flier = eastbound();
    let own = point("USR001", PointKind::User, 90.0, 10.0);
    edit(&mut flier, PlanEdit::Insert(usize::MAX, Box::new(own)));
    let mut catalog = Catalog::default();
    catalog.store(&flier.suite.fms.plan).unwrap();
    let number = catalog.plans()[0].number();
    catalog.copy(number).unwrap();
    let dock = point("DOCK", PointKind::User, 90.0, 12.0);
    catalog.move_point("USR001", &dock);
    assert_eq!(names(&catalog), ["ALPHA / DOCK", "ALPHA / DOCK 2"]);
    let end = catalog.plans()[1].plan().points().next_back().cloned();
    assert_eq!(end, Some(dock));
}

/// The memory is a file.
#[test]
fn what_no_unit_has_written_is_put_right() {
    let (mut catalog, _) = with_one();
    let number = catalog.plans()[0].number();
    catalog.copy(number).unwrap();
    let [first, second] = [0, 1].map(|place| catalog.plans()[place].clone());
    assert_eq!(catalog.clone().sound(), catalog);
    let written = |plans: &[&crate::suite::fms::CatalogPlan], last: u32| {
        let bytes = postcard::to_stdvec(&(plans, last)).unwrap();
        postcard::from_bytes::<Catalog>(&bytes).unwrap().sound()
    };
    // Alike in number and name, or in the wrong order.
    let twice = written(&[&first, &first, &second], 0);
    let all = ["ALPHA / CHARL", "ALPHA / CHARL 2", "ALPHA / CHARL 3"];
    assert_eq!(names(&twice), all);
    let mut numbers: Vec<_> = twice.plans().iter().map(|kept| kept.number()).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), 3);
    assert_eq!(names(&written(&[&second, &first], 7)), all[..2]);
    // The numbers after the highest that there is would be those of others.
    let mut last = written(&[&first], u32::MAX);
    for number in [2, 3] {
        last.copy(1).unwrap();
        let highest = last.plans().iter().map(|kept| kept.number()).max();
        assert_eq!(highest, Some(number));
    }
    let many = [&first; 120];
    assert_eq!(written(&many, 0).plans().len(), 99);
    // A place that is none.
    let mut plan = first.plan().clone();
    plan.legs[1].lead_to(crate::navdata::NavPoint {
        at: crate::earth::LatLon::new(f64::NAN, 0.0),
        ..point("BRAVO", PointKind::Fix, 0.0, 0.0)
    });
    let mut broken = Catalog::default();
    broken.store(&plan).unwrap();
    assert!(broken.sound().plans().is_empty());
}
