//! What the navigator would fly after its plan was changed on a map.

use super::super::steering::at_navigator;
use super::*;
use crate::navdata::{AirwayLeg, AirwayLevel, NavDb};
use crate::suite::fms::{Here, Navigation, NavigationDraft};

/// An aircraft whose navigator flies ALPHA, BRAVO, CHARL, on the way to BRAVO.
fn flying() -> Flier {
    let mut flier = eastbound();
    for command in [
        PlanCommand::Replace(Box::new(flier.suite.fms.plan.clone())),
        PlanCommand::ActivateLeg(1),
    ] {
        flier.ask(at_navigator(command)).unwrap();
    }
    flier.fly(0.1);
    flier
}

fn navigation(flier: &Flier) -> &Navigation {
    &flier.suite.fms.navigator.flown
}

fn here(flier: &Flier) -> Here {
    Here {
        at: flier.suite.sensed.gps.map(|fix| fix.at),
        variation_deg: flier.suite.flight.variation_deg,
    }
}

fn into(leg: usize, ident: &str) -> Vec<PlanEdit> {
    [PlanEdit::Insert(leg, Box::new(fix(ident)))].into()
}

fn names(navigation: &Navigation) -> Vec<&str> {
    navigation.plan.legs.iter().map(|leg| leg.ident()).collect()
}

fn goal(navigation: &Navigation) -> (LegKind, &str) {
    let leg = navigation.leg.as_ref().unwrap();
    (leg.kind, leg.to.ident())
}

#[test]
fn the_navigator_flies_on_as_it_did_until_the_changes_are_done() {
    let mut flier = flying();
    let world = World::default();
    let mut draft = NavigationDraft::of(navigation(&flier));
    assert!(!draft.is_changed() && !draft.has_way_back());
    draft.step(into(2, "ONE"), here(&flier), &world).unwrap();
    draft.step(into(4, "LAST"), here(&flier), &world).unwrap();
    assert!(draft.is_changed() && draft.has_way_back());
    let all = ["ALPHA", "BRAVO", "ONE", "CHARL", "LAST"];
    assert_eq!(names(draft.tried()), all);
    assert_eq!(goal(draft.tried()), (LegKind::Plan(1), "BRAVO"));
    assert_eq!(names(navigation(&flier)), ["ALPHA", "BRAVO", "CHARL"]);
    for command in draft.commands().to_vec() {
        flier.ask(at_navigator(command)).unwrap();
    }
    assert_eq!(names(navigation(&flier)), all);
    assert_eq!(goal(navigation(&flier)), (LegKind::Plan(1), "BRAVO"));
}

#[test]
fn a_waypoint_in_the_leg_that_is_flown_is_flown_to_direct() {
    let mut flier = flying();
    let world = World::default();
    let mut draft = NavigationDraft::of(navigation(&flier));
    draft.step(into(1, "ONE"), here(&flier), &world).unwrap();
    assert_eq!(goal(draft.tried()), (LegKind::DirectToPlan(1), "ONE"));
    // The next one goes before it, and is flown to in its place.
    draft.step(into(1, "TWO"), here(&flier), &world).unwrap();
    assert_eq!(goal(draft.tried()), (LegKind::DirectToPlan(1), "TWO"));
    for command in draft.commands().to_vec() {
        flier.ask(at_navigator(command)).unwrap();
    }
    let all = ["ALPHA", "TWO", "ONE", "BRAVO", "CHARL"];
    assert_eq!(names(navigation(&flier)), all);
    assert_eq!(goal(navigation(&flier)), (LegKind::DirectToPlan(1), "TWO"));
}

#[test]
fn the_plan_can_come_to_that_waypoint_once_more() {
    let flier = flying();
    let world = World::default();
    let mut draft = NavigationDraft::of(navigation(&flier));
    draft.step(into(0, "ONE"), here(&flier), &world).unwrap();
    draft.step(into(4, "ONE"), here(&flier), &world).unwrap();
    draft.step(into(2, "ONE"), here(&flier), &world).unwrap();
    let all = ["ONE", "ALPHA", "ONE", "BRAVO", "CHARL", "ONE"];
    assert_eq!(names(draft.tried()), all);
    assert_eq!(goal(draft.tried()), (LegKind::DirectToPlan(2), "ONE"));
}

#[test]
fn nine_steps_can_be_taken_back_and_no_more() {
    let flier = flying();
    let world = World::default();
    let mut draft = NavigationDraft::of(navigation(&flier));
    let names_of_all = ["ONE", "TWO"].into_iter().cycle();
    for name in names_of_all.take(NavigationDraft::BACK + 2) {
        draft.step(into(1, name), here(&flier), &world).unwrap();
    }
    let mut back = 0;
    while draft.undo(here(&flier), &world).is_ok() {
        back += 1;
    }
    assert_eq!(back, NavigationDraft::BACK);
    assert!(draft.is_changed() && !draft.has_way_back());
    assert_eq!(
        names(draft.tried()),
        ["ALPHA", "TWO", "ONE", "BRAVO", "CHARL"]
    );
}

#[test]
fn with_the_last_step_gone_the_navigator_would_fly_as_it_does() {
    let flier = flying();
    let world = World::default();
    let mut draft = NavigationDraft::of(navigation(&flier));
    draft.step(into(1, "ONE"), here(&flier), &world).unwrap();
    draft.undo(here(&flier), &world).unwrap();
    assert_eq!(draft, NavigationDraft::of(navigation(&flier)));
}

#[test]
fn a_step_that_cannot_be_changes_nothing() {
    let flier = flying();
    let world = World::default();
    let mut draft = NavigationDraft::of(navigation(&flier));
    draft.step(into(1, "ONE"), here(&flier), &world).unwrap();
    let kept = draft.clone();
    let edits = [into(1, "TWO"), [PlanEdit::Remove(40)].into()].concat();
    draft.step(edits, here(&flier), &world).unwrap_err();
    assert_eq!(draft, kept);
}

#[test]
fn the_steps_stay_while_only_the_aircraft_goes_on() {
    let mut flier = flying();
    let world = World::default();
    let mut draft = NavigationDraft::of(navigation(&flier));
    draft.step(into(1, "ONE"), here(&flier), &world).unwrap();
    // At BRAVO, the changed plan has a waypoint less that lies ahead.
    flier
        .ask(at_navigator(PlanCommand::ActivateLeg(2)))
        .unwrap();
    assert!(draft.follow(navigation(&flier), here(&flier), &world));
    assert_eq!(names(draft.tried()), ["ALPHA", "ONE", "BRAVO", "CHARL"]);
    assert_eq!(goal(draft.tried()), (LegKind::Plan(3), "CHARL"));
    assert!(draft.has_way_back());
    // Another plan is not the one that was changed.
    flier
        .ask(at_navigator(PlanCommand::Edit(PlanEdit::Remove(0))))
        .unwrap();
    assert!(!draft.follow(navigation(&flier), here(&flier), &world));
    assert_eq!(draft, NavigationDraft::of(navigation(&flier)));
    assert!(draft.follow(navigation(&flier), here(&flier), &world));
}

#[test]
fn an_airway_is_joined_where_the_plan_meets_it() {
    let world = World::default();
    let way = world.airway("V1", "CHARL", "TSV");
    let [charl, bravo, tsv] = &way[..] else {
        panic!("{way:?}");
    };
    let leg = |ends: [&crate::navdata::NavPoint; 2]| AirwayLeg {
        route: "V1".to_owned(),
        level: AirwayLevel::Low,
        ends: ends.map(Clone::clone),
        minimum_ft: None,
    };
    let along = |index: usize, exit: &str| PlanEdit::InsertAirway {
        index,
        route: "V1".to_owned(),
        exit: exit.to_owned(),
    };
    let begun = begun();
    let plan = begun.plan();
    let end = plan.legs.len();
    for ends in [[bravo, tsv], [tsv, bravo]] {
        // The last waypoint is CHARL, which is on it.
        assert_eq!(
            plan.along_airway(end, &leg(ends), &world),
            [along(2, "TSV")]
        );
        // And ALPHA is not, and lies nearer to BRAVO than to TSV.
        let entry = PlanEdit::Insert(1, Box::new(bravo.clone()));
        assert_eq!(
            plan.along_airway(1, &leg(ends), &world),
            [entry, along(1, "TSV")]
        );
    }
    let entry = PlanEdit::Insert(0, Box::new(charl.clone()));
    assert_eq!(
        plan.along_airway(0, &leg([charl, bravo]), &world),
        [entry, along(0, "BRAVO")]
    );
}

#[test]
fn the_leg_that_is_flown_direct_is_where_it_is_drawn() {
    let mut flier = flying();
    let to = flier.suite.fms.plan.legs[2].point().unwrap().clone();
    flier
        .ask(at_navigator(PlanCommand::DirectTo(Box::new(to), None)))
        .unwrap();
    let flown = navigation(&flier);
    let leg = flown.leg.as_ref().unwrap();
    assert_eq!(leg.kind, LegKind::DirectToPlan(2));
    let begins = leg.from.unwrap();
    let from = |place: LatLon| move |from: LatLon, _: LatLon| (from == place).then_some(1.0);
    assert_eq!(flown.leg_near(from(begins)), Some(2));
    let bravo = flown.plan.legs[1].place().unwrap();
    assert_eq!(flown.leg_near(from(bravo)), None);
    assert_eq!(flown.plan.leg_near(from(bravo)), Some(2));
}
