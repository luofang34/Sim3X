//! The stretch for which the crew plans at the navigator (190-01004-03 Rev. P, sec. 14.5).

use std::string::String;
use std::vec;

use sim3x_avionics::demo::called;
use sim3x_avionics::legs::{End, Fix, Leg, Path};
use sim3x_avionics::navdata::{ProcedureKind as Kind, ProcedureLeg};
use sim3x_navigator::{
    PlanPart, StretchFacts, StretchSide, StretchTouch, UtilityKey, UtilityTouch,
};

use super::procedures::coded;
use super::*;

impl Planning {
    pub(super) fn stretch(&mut self, touch: StretchTouch) {
        self.touch(Touch::Utility(UtilityTouch::Stretch(touch)));
    }

    /// On the page for the fuel.
    fn fuelling(idents: &[&str]) -> Self {
        let mut planning = Self::with(idents);
        planning.touch(Touch::Back);
        planning.open_utility(UtilityKey::FuelPlan);
        planning
    }

    /// Opens a page of the utilities from the Home page.
    pub(super) fn open_utility(&mut self, key: UtilityKey) {
        self.touch(Touch::Home(HomeKey::Utilities));
        self.touch(Touch::Utility(UtilityTouch::Key(key)));
    }

    /// What the unit is told of the stretch.
    pub(super) fn stretch_facts(&self) -> StretchFacts {
        self.bench.told.navigator.plan.unwrap().stretch.unwrap()
    }

    pub(super) fn stretch_ends(&self) -> [String; 2] {
        self.stretch_facts()
            .names
            .map(|name| name.as_str().to_owned())
    }

    /// How long it is, and how far to its end, miles.
    pub(super) fn miles(&self) -> [Option<f64>; 2] {
        let told = self.stretch_facts();
        [told.distance, told.total].map(|miles| miles.map(|miles| miles.get()))
    }

    /// The point that is so called.
    fn place_named(&self, ident: &str) -> NavPoint {
        self.world.named(ident, self.at()).remove(0)
    }

    /// The crew types an identifier for the end at `side`.
    fn type_end(&mut self, side: StretchSide, ident: &str) {
        self.stretch(StretchTouch::End(side));
        for sign in ident.chars() {
            self.touch(Touch::Sign(sign));
        }
        self.touch(Touch::Enter);
    }
}

pub(super) fn is_near(miles: Option<f64>, nm: f64) -> bool {
    miles.is_some_and(|miles| (miles - nm).abs() < 1e-6)
}

/// Sec. 14.5.1. The ends are those of the leg that is flown, until the crew has chosen others.
#[test]
fn between_two_places_it_is_the_shortest_way() {
    let mut planning = Planning::fuelling(&["BRAVO", "ALPHA", "KTST"]);
    assert_eq!(planning.flown().active_index(), Some(1));
    assert_eq!(planning.stretch_ends(), ["BRAVO", "ALPHA"]);
    // It is the point before that leg, and not the first of the plan.
    planning.display(PlanCommand::ActivateLeg(2)).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.stretch_ends(), ["ALPHA", "KTST"]);
    planning.display(PlanCommand::ActivateLeg(1)).unwrap();
    planning.step();
    planning.step();
    let far = |from: LatLon, to: LatLon| from.distance_nm(to);
    let [bravo, alpha, field] =
        ["BRAVO", "ALPHA", "KTST"].map(|name| planning.place_named(name).at);
    assert_eq!(planning.miles()[0], planning.miles()[1]);
    assert!(is_near(planning.miles()[0], far(bravo, alpha)));
    planning.type_end(StretchSide::To, "KTST");
    assert_eq!(planning.stretch_ends(), ["BRAVO", "KTST"]);
    assert!(is_near(planning.miles()[0], far(bravo, field)));
    planning.type_end(StretchSide::From, "ALPHA");
    assert!(is_near(planning.miles()[1], far(alpha, field)));
    planning.stretch(StretchTouch::Here);
    let told = planning.stretch_facts();
    assert_eq!(told.waypoints[0], None);
    assert!(is_near(planning.miles()[0], far(planning.at(), field)));
    assert_eq!((told.part, told.beside), (None, [None; 2]));
    planning.bench.readings.navigator.fix = None;
    planning.step();
    planning.step();
    assert_eq!(planning.miles(), [None; 2]);
}

/// A direct course outside the plan has only an end.
#[test]
fn a_direct_course_begins_at_no_waypoint() {
    let mut planning = Planning::fuelling(&["BRAVO", "KTST"]);
    let alpha = planning.place_named("ALPHA");
    let direct = PlanCommand::DirectTo(alpha.into(), None);
    planning.display(direct).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.stretch_ends(), ["", "ALPHA"]);
    assert_eq!(planning.miles(), [None; 2]);
    // The plan that is not flown counts from where it begins.
    planning.stretch(StretchTouch::Mode);
    let [bravo, field] = ["BRAVO", "KTST"].map(|name| planning.place_named(name).at);
    assert!(is_near(planning.miles()[0], bravo.distance_nm(field)));
}

/// Sec. 14.5.2. The leg that is flown counts from the aircraft, and all of the plan with it.
#[test]
fn along_the_plan_it_is_as_far_as_the_display_has_it() {
    let mut planning = Planning::fuelling(&["BRAVO", "ALPHA", "KTST"]);
    planning.stretch(StretchTouch::Mode);
    let listed = planning.flown().listed(&[]);
    assert_eq!(planning.stretch_ends(), ["BRAVO", "KTST"]);
    let told = planning.stretch_facts();
    assert_eq!(told.part, Some(PlanPart::Whole));
    assert!(is_near(planning.miles()[0], listed[2].total_nm.unwrap()));
    assert_eq!(planning.miles()[0], planning.miles()[1]);
    assert_eq!(told.beside[0], None);
    planning.touch(Touch::Utility(UtilityTouch::Compute));
    planning.stretch(StretchTouch::Behind);
    assert_eq!(planning.stretch_ends(), ["BRAVO", "ALPHA"]);
    assert_eq!(planning.stretch_facts().beside[0], Some(PlanPart::Whole));
    assert!(is_near(planning.miles()[0], listed[1].nm.unwrap()));
    assert!(is_near(planning.miles()[1], listed[1].total_nm.unwrap()));
    planning.stretch(StretchTouch::Behind);
    assert_eq!(planning.stretch_ends(), ["ALPHA", "KTST"]);
    assert_eq!(planning.stretch_facts().beside[1], None);
    assert!(is_near(planning.miles()[0], listed[2].nm.unwrap()));
    assert!(is_near(planning.miles()[1], listed[2].total_nm.unwrap()));
    planning.stretch(StretchTouch::Before);
    assert_eq!(planning.stretch_ends(), ["BRAVO", "ALPHA"]);
    // A leg behind the aircraft has no length any more.
    planning.display(PlanCommand::ActivateLeg(2)).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.stretch_ends(), ["BRAVO", "ALPHA"]);
    assert_eq!(planning.miles(), [None; 2]);
}

/// What is flown when the aircraft does not land is no part of it.
#[test]
fn with_an_approach_the_plan_ends_where_that_does() {
    let mut planning = Planning::fuelling(&["BRAVO", "KTST"]);
    planning.stretch(StretchTouch::Mode);
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    planning.step();
    let runway = planning.idents().iter().position(|ident| *ident == "RW09");
    let runway = runway.unwrap();
    let listed = planning.flown().listed(&[]);
    let last = listed.iter().rev().find_map(|leg| leg.total_nm).unwrap();
    let to_runway = listed[runway].total_nm.unwrap();
    assert!(to_runway < last, "{to_runway}, {last}");
    assert!(is_near(planning.miles()[0], to_runway));
}

/// While that is flown it is all that lies ahead, to the last waypoint: how long the hold there
/// lasts nobody knows.
#[test]
fn a_missed_approach_that_is_flown_counts_to_its_last_waypoint() {
    let mut planning = Planning::fuelling(&["BRAVO", "KTST"]);
    planning.world = World::coded();
    planning.stretch(StretchTouch::Mode);
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09Y".into(),
        transition: Some("NORTH".into()),
        activate: true,
    };
    planning.display(load).unwrap();
    planning.step();
    let mut legs = planning.flown().plan.legs.iter();
    let hold = legs.rposition(|leg| matches!(leg.leg().path(), Path::Hold { .. }));
    let hold = hold.unwrap();
    planning
        .display(PlanCommand::ActivateLeg(hold - 1))
        .unwrap();
    planning.step();
    planning.step();
    let listed = planning.flown().listed(&[]);
    assert_eq!(hold + 1, listed.len());
    assert_eq!(listed[hold].total_nm, None);
    assert!(is_near(
        planning.miles()[0],
        listed[hold - 1].total_nm.unwrap()
    ));
}

/// A leg along the track to `place` that no place ends, which no database gives. There is no
/// way along it where it begins at that place.
fn without_way(place: LatLon) -> ProcedureLeg {
    const CREW: u8 = 6;
    let ident = called("NOWAY");
    let mut leg = postcard::to_allocvec(&Leg::track(Fix { ident, at: place })).unwrap();
    // The path has the first byte, and what ends the leg the second.
    leg[1] = CREW;
    let leg: Leg = postcard::from_bytes(&leg).unwrap();
    assert_eq!((*leg.path(), *leg.end()), (Path::Track, End::Crew));
    ProcedureLeg { leg, point: None }
}

/// Nobody knows how far it is to where the aircraft cannot fly.
#[test]
fn behind_a_leg_that_cannot_be_flown_it_has_no_length() {
    let mut planning = Planning::fuelling(&["BRAVO", "KTST"]);
    let mut arrival = coded(Kind::Arrival, "COMES2", &["COAST", "NEAR"]);
    let (_, legs) = &mut arrival.ways[0];
    let coast = legs[0].point.clone().unwrap().at;
    legs.insert(1, without_way(coast));
    planning.world.procedures = vec![arrival];
    planning.stretch(StretchTouch::Mode);
    assert!(planning.miles()[0].is_some());
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "COMES2".into(),
        transition: Some("COAST".into()),
        activate: false,
    };
    planning.display(load).unwrap();
    planning.display(PlanCommand::ActivateLeg(1)).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.idents()[1..4], ["COAST", "NOWAY", "NEAR"]);
    assert_eq!(planning.miles(), [None; 2]);
    planning.touch(Touch::Utility(UtilityTouch::Compute));
    planning.stretch(StretchTouch::Behind);
    assert_eq!(planning.stretch_ends(), ["BRAVO", "COAST"]);
    assert!(planning.miles()[1].is_some());
}

/// Legs before it that come and go leave the chosen one, and without it all of the plan is chosen.
#[test]
fn a_leg_that_moves_down_the_plan_is_still_the_chosen_one() {
    let mut planning = Planning::fuelling(&["BRAVO", "ALPHA", "KTST"]);
    planning.stretch(StretchTouch::Mode);
    planning.stretch(StretchTouch::Leg);
    planning.stretch(StretchTouch::Line(2));
    assert_eq!(planning.stretch_ends(), ["ALPHA", "KTST"]);
    let extra = planning.place_named("BRAVO");
    let insert = PlanCommand::Edit(PlanEdit::Insert(2, extra.into()));
    planning.display(insert).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.stretch_ends(), ["BRAVO", "KTST"]);
    let told = planning.stretch_facts();
    assert!(matches!(told.part, Some(PlanPart::Leg(point)) if point.place == 3));
    planning
        .display(PlanCommand::Edit(PlanEdit::Remove(3)))
        .unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.stretch_facts().part, Some(PlanPart::Whole));
}

/// The gauges of both tanks tell together what is on board, and one alone tells nothing.
#[test]
fn the_unit_is_told_the_fuel_of_both_tanks_and_the_flow() {
    let mut planning = Planning::fuelling(&["BRAVO", "KTST"]);
    let told = |planning: &Planning| {
        let sensors = planning.bench.told.navigator.sensors;
        [sensors.fuel_gal, sensors.flow_gph]
    };
    let engine = &mut planning.bench.readings.engine;
    engine.fuel_left_gal = Some(20.0);
    engine.fuel_right_gal = Some(12.5);
    engine.fuel_flow_gph = Some(9.0);
    planning.step();
    planning.step();
    assert_eq!(told(&planning), [Some(32.5), Some(9.0)]);
    planning.bench.readings.engine.fuel_right_gal = None;
    planning.step();
    planning.step();
    assert_eq!(told(&planning), [None, Some(9.0)]);
}
