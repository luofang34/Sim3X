//! The points that an airway puts into the plan.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::{eastbound, idents, insert};
use crate::command::Command;
use crate::demo::Flier;
use crate::legs::{Length, Side};
use crate::refusal::Refusal;
use crate::suite::fms::{CrewHold, PlanCommand, PlanEdit, PlanLeg, PointOrigin};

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

/// A plan over CHARL, which the airway V1 leads through, and to a point beyond.
fn joined() -> Flier {
    let mut flier = eastbound();
    insert(&mut flier, "DELTA", 90.0, 40.0);
    edit(&mut flier, along(2, "TSV")).unwrap();
    flier
}

fn along(index: usize, exit: &str) -> PlanEdit {
    PlanEdit::InsertAirway {
        index,
        route: "V1".to_owned(),
        exit: exit.to_owned(),
    }
}

fn edit(flier: &mut Flier, edit: PlanEdit) -> Result<(), Refusal> {
    flier.ask(Command::Plan(PlanCommand::Edit(edit)))
}

/// The airway of each leg.
fn airways(flier: &Flier) -> Vec<Option<String>> {
    let plan = &flier.suite.fms.plan;
    let places = 0..plan.legs.len();
    places
        .map(|place| plan.airway_at(place).map(ToOwned::to_owned))
        .collect()
}

fn on(places: [bool; 6]) -> Vec<Option<String>> {
    places.map(|is_on| is_on.then(|| "V1".to_owned())).to_vec()
}

#[test]
fn an_airway_is_known_by_each_of_its_points() {
    let flier = joined();
    let all = ["ALPHA", "BRAVO", "CHARL", "BRAVO", "TSV", "DELTA"];
    assert_eq!(idents(&flier), all);
    assert_eq!(
        airways(&flier),
        on([false, false, false, true, true, false])
    );
    let plan = &flier.suite.fms.plan;
    let around = [0, 1, 2, 3, 4, 5, 6].map(|place| plan.airway_around(place));
    let whole = Some(3..5);
    let none = None;
    assert_eq!(
        around,
        [
            none.clone(),
            none.clone(),
            none.clone(),
            whole.clone(),
            whole,
            none.clone(),
            none
        ]
    );
    assert_eq!(plan.airway_entry(3), Some(2));
    assert_eq!(plan.airway_entry(0), None);
}

#[test]
fn an_airway_is_taken_out_whole() {
    for place in [3, 4] {
        let mut flier = joined();
        edit(&mut flier, PlanEdit::RemoveAirway(place)).unwrap();
        assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "DELTA"]);
    }
    let mut flier = joined();
    for place in [2, 5, 6] {
        let gone = edit(&mut flier, PlanEdit::RemoveAirway(place));
        assert_eq!(gone, Err(Refusal::NoSuchWaypoint));
    }
    assert_eq!(idents(&flier).len(), 6);
}

#[test]
fn another_airway_takes_the_place_of_one() {
    let other = |route: &str, exit: &str| PlanEdit::ReplaceAirway {
        place: 4,
        route: route.to_owned(),
        exit: exit.to_owned(),
    };
    let mut flier = joined();
    edit(&mut flier, other("V1", "BRAVO")).unwrap();
    let all = ["ALPHA", "BRAVO", "CHARL", "BRAVO", "DELTA"];
    assert_eq!(idents(&flier), all);

    // One that does not lead there leaves the plan as it is.
    let mut flier = joined();
    let before = flier.suite.fms.plan.clone();
    let refused = edit(&mut flier, other("V1", "NOWHERE"));
    assert_eq!(refused, Err(Refusal::AirwayNotJoined));
    assert_eq!(flier.suite.fms.plan, before);
    // And without the waypoint where it was joined there is nowhere to join another.
    let mut flier = joined();
    for _ in 0..3 {
        edit(&mut flier, PlanEdit::Remove(0)).unwrap();
    }
    let before = flier.suite.fms.plan.clone();
    let place = PlanEdit::ReplaceAirway {
        place: 0,
        route: "V1".to_owned(),
        exit: "BRAVO".to_owned(),
    };
    assert_eq!(edit(&mut flier, place), Err(Refusal::NoSuchWaypoint));
    assert_eq!(flier.suite.fms.plan, before);
}

#[test]
fn a_hold_and_a_point_along_the_plan_do_not_part_an_airway() {
    let mut flier = eastbound();
    let hold = CrewHold {
        inbound_deg: 90.0,
        turn: Side::Right,
        length: Length::Time(60.0),
        cleared_s: None,
    };
    edit(&mut flier, along(2, "TSV")).unwrap();
    edit(&mut flier, PlanEdit::Hold(3, hold)).unwrap();
    edit(&mut flier, PlanEdit::Hold(2, hold)).unwrap();
    edit(&mut flier, PlanEdit::AlongTrack(6, -3)).unwrap();
    let plan = &flier.suite.fms.plan;
    let all = [
        "ALPHA", "BRAVO", "CHARL", "CHARL", "BRAVO", "BRAVO", "TSV-3", "TSV",
    ];
    assert_eq!(idents(&flier), all);
    assert_eq!(plan.airway_around(5), Some(4..8));
    assert_eq!(plan.airway_around(3), None, "the hold where it is joined");
    assert_eq!(plan.airway_entry(4), Some(2));
}

/// The aircraft holds before it flies along the airway, and not at the end of that.
#[test]
fn an_airway_begins_behind_the_hold_where_it_is_joined() {
    let mut flier = eastbound();
    let hold = CrewHold {
        inbound_deg: 90.0,
        turn: Side::Right,
        length: Length::Time(60.0),
        cleared_s: None,
    };
    edit(&mut flier, PlanEdit::Hold(2, hold)).unwrap();
    edit(&mut flier, along(2, "TSV")).unwrap();
    let all = ["ALPHA", "BRAVO", "CHARL", "CHARL", "BRAVO", "TSV"];
    assert_eq!(idents(&flier), all);
    let holds = flier.suite.fms.plan.legs.iter().map(PlanLeg::is_crew_hold);
    let holds: Vec<_> = holds.collect();
    assert_eq!(holds, [false, false, false, true, false, false]);
}

#[test]
fn an_airway_is_flown_the_other_way_when_the_plan_is_turned_round() {
    let mut flier = joined();
    edit(&mut flier, PlanEdit::Invert).unwrap();
    let all = ["DELTA", "TSV", "BRAVO", "CHARL", "BRAVO", "ALPHA"];
    assert_eq!(idents(&flier), all);
    assert_eq!(
        airways(&flier),
        on([false, false, true, true, false, false])
    );
}
