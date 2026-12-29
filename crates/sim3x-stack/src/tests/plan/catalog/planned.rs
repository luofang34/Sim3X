//! The planning of the fuel and of a trip along one of them (sec. 14.4.2 and 14.5.2).

use sim3x_avionics::earth::LatLon;
use sim3x_navigator::{PlanPart, StretchTouch, UtilityKey, UtilityTouch};

use super::super::stretch::is_near;
use super::*;

const COMPUTE: Touch = Touch::Utility(UtilityTouch::Compute);

impl Planning {
    /// Stores the plan over `idents`, takes `ALPHA` out of the one that is flown, and plans along
    /// the stored one on the page behind `key`.
    fn along_a_stored_one(idents: &[&str], key: UtilityKey) -> Self {
        let mut planning = Self::with(idents);
        planning.store();
        let alpha = idents.iter().position(|ident| *ident == "ALPHA").unwrap();
        let remove = PlanCommand::Edit(PlanEdit::Remove(alpha));
        planning.display(remove).unwrap();
        planning.touch(Touch::Back);
        planning.touch(Touch::Back);
        planning.open_utility(key);
        planning.stretch(StretchTouch::Mode);
        planning.stretch(StretchTouch::Plan);
        planning.stretch(StretchTouch::Line(1));
        planning
    }

    /// The legs that the unit is told of the plan along which its crew plans.
    fn legs_to_choose(&self) -> Vec<String> {
        let listed = self.bench.told.navigator.catalog.unwrap().listed.unwrap();
        let rows = listed.plan.rows.into_iter().flatten();
        rows.map(|row| row.ident.as_str().to_owned()).collect()
    }
}

fn far(way: &[LatLon]) -> f64 {
    let legs = way.windows(2);
    legs.map(|leg| leg[0].distance_nm(leg[1])).sum()
}

/// Nobody flies it, so that every leg has a length, and it counts from its first point.
#[test]
fn it_is_as_long_as_from_its_first_point_whatever_is_flown() {
    let idents = ["BRAVO", "ALPHA", "KTST"];
    let mut planning = Planning::along_a_stored_one(&idents, UtilityKey::FuelPlan);
    let way = planning.places(&idents);
    assert_eq!(planning.idents(), ["BRAVO", "KTST"]);
    assert_eq!(planning.stretch_ends(), ["BRAVO", "KTST"]);
    assert_eq!(planning.stretch_facts().part, Some(PlanPart::Whole));
    assert!(is_near(planning.miles()[0], far(&way)));
    assert_eq!(planning.miles()[0], planning.miles()[1]);
    assert_eq!(planning.legs_to_choose(), idents);
    planning.touch(COMPUTE);
    planning.stretch(StretchTouch::Behind);
    assert_eq!(planning.stretch_ends(), ["BRAVO", "ALPHA"]);
    assert!(is_near(planning.miles()[1], far(&way[..2])));
    planning.stretch(StretchTouch::Behind);
    assert_eq!(planning.stretch_ends(), ["ALPHA", "KTST"]);
    assert!(is_near(planning.miles()[0], far(&way[1..])));
    assert!(is_near(planning.miles()[1], far(&way)));
    assert_eq!(planning.stretch_facts().beside[1], None);
    // The one that is flown has two points, and is chosen again.
    planning.touch(COMPUTE);
    planning.stretch(StretchTouch::Plan);
    planning.stretch(StretchTouch::Line(0));
    let here = [planning.at(), way[2]];
    assert!((planning.miles()[0].unwrap() - far(&here)).abs() < 0.1);
}

#[test]
fn a_trip_along_it_leads_over_its_points_and_clears_their_ground() {
    let idents = ["BRAVO", "ALPHA", "KTST", "TSV"];
    let mut planning = Planning::along_a_stored_one(&idents, UtilityKey::TripPlan);
    let way = planning.places(&idents);
    assert_eq!(planning.way(), way);
    assert_eq!(planning.clears_ft(), planning.clear_over(&way));
    assert!(planning.clears_ft().is_some());
    planning.touch(COMPUTE);
    planning.stretch(StretchTouch::Behind);
    assert_eq!(planning.way(), way[..2]);
    assert_eq!(planning.clears_ft(), planning.clear_over(&way[..2]));
}

/// What is flown when the aircraft does not land is no part of it either.
#[test]
fn with_an_approach_it_ends_where_that_does() {
    let mut planning = Planning::with(&["BRAVO", "KTST"]);
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.store();
    planning.touch(Touch::Back);
    planning.touch(Touch::Back);
    planning.open_utility(UtilityKey::FuelPlan);
    planning.stretch(StretchTouch::Mode);
    planning.stretch(StretchTouch::Plan);
    planning.stretch(StretchTouch::Line(1));
    let stored = planning.bench.stack.stored_plans().unwrap();
    let listed = stored.plans()[0].plan().listed();
    let idents = planning.idents();
    let runway = idents.iter().position(|ident| *ident == "RW09").unwrap();
    let last = listed.iter().rev().find_map(|leg| leg.total_nm).unwrap();
    let to_runway = listed[runway].total_nm.unwrap();
    assert!(to_runway < last, "{to_runway}, {last}");
    assert!(is_near(planning.miles()[0], to_runway));
}

/// Another plan does not take its place unasked.
#[test]
fn once_it_is_taken_out_nothing_is_known_of_it() {
    let idents = ["BRAVO", "ALPHA", "KTST"];
    let mut planning = Planning::along_a_stored_one(&idents, UtilityKey::TripPlan);
    planning.touch(Touch::Back);
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::FlightPlan));
    planning.open_catalog();
    planning.route(0, RouteKey::Delete);
    assert!(planning.plans().is_empty());
    planning.touch(Touch::Back);
    planning.touch(Touch::Back);
    planning.open_utility(UtilityKey::TripPlan);
    let told = planning.bench.told.navigator;
    assert_eq!(told.plan.unwrap().stretch, None);
    let listed = told.catalog.unwrap().listed.unwrap();
    assert!(listed.name.is_empty());
    assert_eq!(listed.plan.count, 0);
}
