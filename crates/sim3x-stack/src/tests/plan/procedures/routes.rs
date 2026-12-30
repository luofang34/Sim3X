//! Departures and arrivals (190-01004-03 Rev. P, sec. 6.2 and 6.3).

use std::vec;

use sim3x_avionics::demo::{Procedure, point};
use sim3x_avionics::navdata::{ApproachGuidance, FixRole, ProcedureHead, ProcedureLeg};
use sim3x_navigator::{AirportKey, InfoTouch, SelectionView};

use super::*;

/// A procedure of the field called `key`, along the fixes of each way. `COAST` is where it is
/// joined or left.
pub(in crate::tests::plan) fn coded(kind: Kind, key: &str, fixes: &[&str]) -> Procedure {
    let to = |ident: &&str| {
        let from_field_nm = match *ident {
            "COAST" => 30.0,
            "NEAR" => 10.0,
            _ => 20.0,
        };
        let at = point(ident, PointKind::Fix, 90.0, from_field_nm);
        ProcedureLeg::to(at, FixRole::Enroute)
    };
    Procedure {
        airport: "KTST".to_owned(),
        head: ProcedureHead {
            key: key.to_owned(),
            title: key.to_owned(),
            kind,
            runway: None,
            guidance: ApproachGuidance::Lnav,
            also: Vec::new(),
            transitions: vec!["COAST".to_owned()],
        },
        ways: vec![(Some("COAST".to_owned()), fixes.iter().map(to).collect())],
    }
}

/// On the page with the procedures of a plan along `idents`, at a field with a departure for two
/// runways and an arrival for all.
pub(super) fn along(idents: &[&str]) -> Planning {
    let mut planning = Planning::with(idents);
    planning.world.procedures = vec![
        coded(Kind::Departure, "GOING1.RW09", &["EAST", "COAST"]),
        coded(Kind::Departure, "GOING1.RW27", &["WEST", "COAST"]),
        coded(Kind::Arrival, "COMES2", &["COAST", "NEAR"]),
    ];
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::Procedures));
    planning
}

impl Planning {
    fn selection(&self) -> SelectionView {
        match self.page() {
            PageView::Procedures(ProceduresView::Selection(view)) => view,
            page => panic!("{page:?}"),
        }
    }

    /// What stands on the key of `kind`.
    fn loaded_name(&mut self, kind: ProcedureKind) -> String {
        self.overview_again();
        let (_, loaded) = self.overview().kinds[kind as usize];
        loaded.unwrap().name.as_str().to_owned()
    }
}

#[test]
fn a_departure_is_loaded_for_the_runway_that_is_chosen() {
    let mut planning = along(&["KTST", "BRAVO"]);
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Departure));
    assert_eq!(planning.named_in_list(), ["GOING1"]);
    planning.procedure(ProcedureTouch::Choose(0));
    // There is one transition, about which nobody asks.
    assert_eq!(planning.named_in_list(), ["RW09", "RW27"]);
    planning.procedure(ProcedureTouch::Choose(1));
    planning.select(SelectionKey::Load);
    assert_eq!(planning.idents(), ["KTST", "WEST", "COAST", "BRAVO"]);
    let name = planning.loaded_name(ProcedureKind::Departure);
    assert_eq!(name, "RW27.GOING1.COAST");

    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Departure));
    planning.procedure(ProcedureTouch::Option(OptionKey::Remove));
    planning.procedure(ProcedureTouch::Accept);
    assert_eq!(planning.idents(), ["KTST", "BRAVO"]);
}

#[test]
fn an_arrival_for_all_runways_says_so() {
    let mut planning = along(&["BRAVO", "KTST"]);
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Arrival));
    assert_eq!(planning.selection().airport.unwrap().as_str(), "KTST");
    planning.select(SelectionKey::Procedure);
    assert_eq!(planning.named_in_list(), ["COMES2"]);
    planning.procedure(ProcedureTouch::Choose(0));
    planning.select(SelectionKey::Load);
    assert_eq!(planning.idents(), ["BRAVO", "COAST", "NEAR", "KTST"]);
    let name = planning.loaded_name(ProcedureKind::Arrival);
    assert_eq!(name, "COAST.COMES2.ALL");
}

/// Sec. 4.2.1.6 and 7.2.3.
#[test]
fn what_a_field_has_is_listed_whole_and_loaded_from_the_plan() {
    let mut planning = along(&["BRAVO", "KTST"]);
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::FlightPlan));
    planning.plan(PlanTouch::Point(1));
    planning.plan(PlanTouch::Waypoint(WaypointKey::Info));
    planning.touch(Touch::Info(InfoTouch::Airport(AirportKey::Procedures)));
    assert_eq!(planning.named_in_list(), ["ILS 09", "RNAV 09", "VISUAL 09"]);
    planning.touch(Touch::Down);
    planning.touch(Touch::Down);
    assert_eq!(
        planning.named_in_list(),
        ["VISUAL 09", "VISUAL 27", "GOING1"]
    );
    planning.touch(Touch::Up);
    planning.touch(Touch::Up);
    planning.procedure(ProcedureTouch::Choose(1));
    planning.select(SelectionKey::LoadAndActivate);
    assert!(planning.flown().on_vectors());
}
