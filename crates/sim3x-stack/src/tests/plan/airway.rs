//! Airways that the crew loads at the navigator (190-01004-03 Rev. P, sec. 4.2.2).

use std::string::String;
use std::{format, vec};

use sim3x_navigator::{AirwayChoice, AirwayKey, AirwayRow, AirwayTouch, PlanRow};

use super::*;

impl Planning {
    /// With the airways of a country: V1 leads from CHARL over BRAVO to TSV, where others cross
    /// it.
    pub(super) fn over(idents: &[&str]) -> Self {
        let mut planning = Self::with(idents);
        planning.world = World {
            airways: World::country().airways,
            more: World::country().more,
            ..World::default()
        };
        planning
    }

    pub(super) fn airway(&mut self, touch: AirwayTouch) {
        self.plan(PlanTouch::Airway(touch));
    }

    /// The rows of the list that is open.
    fn choices(&self) -> Vec<String> {
        let PageView::Planning(PlanPageView::AirwayList(list)) = self.page() else {
            panic!("{:?}", self.page());
        };
        let name = |row: AirwayRow| match row {
            AirwayRow::Airway(name) => name.as_str().to_owned(),
            AirwayRow::Exit(place) => place.waypoint.ident.as_str().to_owned(),
        };
        list.lines.into_iter().flatten().map(name).collect()
    }

    pub(super) fn take(&mut self, name: &str) {
        let nth = self.choices().iter().position(|row| row == name);
        self.airway(AirwayTouch::Row(nth.unwrap()));
    }

    /// Has the airway V1 begin at CHARL, the point at `place`.
    fn join(&mut self, place: usize, exit: &str) {
        self.show(place);
        self.plan(PlanTouch::Waypoint(WaypointKey::LoadAirway));
        self.take("V1");
        self.take(exit);
        self.airway(AirwayTouch::Load);
    }

    /// The list of the plan with its airways and procedures, those rows outside the window too.
    pub(super) fn whole(&self) -> Vec<String> {
        let name = |row: PlanRow| match row.kind {
            RowKind::Airway { legs } => {
                format!("{}.{} {legs}", row.name.as_str(), row.ident.as_str())
            }
            RowKind::Procedure(kind) => kind.as_str().to_owned(),
            _ => row.ident.as_str().to_owned(),
        };
        let plan = self.bench.told.navigator.plan.unwrap();
        let rows: Vec<String> = plan.rows.into_iter().flatten().map(name).collect();
        assert_eq!(rows.len(), plan.lines);
        rows
    }

    /// Opens the options of the airway in the plan.
    fn show_airway(&mut self) {
        self.touch(Touch::Drag(-20));
        let is_it = |line: &Option<PlanLine>| matches!(line, Some(PlanLine::Head(_)));
        let nth = self.list().lines.iter().position(is_it);
        self.plan(PlanTouch::Point(nth.unwrap()));
    }
}

#[test]
fn an_airway_that_is_loaded_at_the_navigator_leads_on_both_screens() {
    let mut planning = Planning::over(&["KTST", "CHARL", "KFAR"]);
    planning.show(1);
    planning.plan(PlanTouch::Waypoint(WaypointKey::LoadAirway));
    assert_eq!(planning.choices(), ["V1"]);
    planning.take("V1");
    assert_eq!(planning.choices(), ["BRAVO", "TSV"], "and not where it is");
    planning.take("TSV");
    planning.airway(AirwayTouch::Load);
    let idents = ["KTST", "CHARL", "BRAVO", "TSV", "KFAR"];
    assert_eq!(planning.idents(), idents);
    let plan = &planning.flown().plan;
    assert_eq!(plan.airway_around(3), Some(2..4));
    assert_eq!(plan.airway_at(3), Some("V1"));
    let rows = ["KTST", "CHARL", "V1.TSV 2", "BRAVO", "TSV", "KFAR"];
    assert_eq!(planning.whole(), rows);
    let told = planning.bench.told.navigator.plan.unwrap();
    let is_under_head = told
        .rows
        .map(|row| row.is_some_and(|row| row.is_under_head));
    assert_eq!(is_under_head[..6], [false, false, false, true, true, false]);
    // The rows go by their places in the plan.
    let places = told.rows.map(|row| row.map(|row| row.place));
    assert_eq!(places[..6], [0, 1, 2, 2, 3, 4].map(Some));
}

// Fig. 4-23 and 4-24.
#[test]
fn the_airways_of_a_waypoint_stand_in_order_and_their_points_too() {
    let mut planning = Planning::over(&["KTST", "TSV", "KFAR"]);
    planning.show(1);
    planning.plan(PlanTouch::Waypoint(WaypointKey::LoadAirway));
    assert_eq!(planning.choices(), ["J80", "V1", "V12"]);
    planning.touch(Touch::Down);
    assert_eq!(planning.choices(), ["V1", "V12", "V44"]);
    planning.take("V12");
    assert_eq!(planning.choices(), ["ELM", "GAMMA"]);
}

#[test]
fn a_waypoint_beside_the_airways_has_none() {
    let mut planning = Planning::over(&["KTST", "ALPHA", "KFAR"]);
    planning.show(1);
    let PageView::Planning(PlanPageView::Options(options)) = planning.page() else {
        panic!("{:?}", planning.page());
    };
    let mut keys = options.keys.into_iter().flatten();
    assert!(keys.any(|key| key == (WaypointKey::LoadAirway, false)));
}

/// The leg that is flown is marked at the airway while its points are hidden.
#[test]
fn an_airway_stands_for_its_points_while_these_are_hidden() {
    let mut planning = Planning::over(&["KTST", "CHARL", "KFAR"]);
    planning.join(1, "TSV");
    planning.display(PlanCommand::ActivateLeg(3)).unwrap();
    planning.step();
    planning.show_airway();
    planning.airway(AirwayTouch::Option(AirwayKey::Collapse));
    planning.touch(Touch::Back);
    assert_eq!(planning.whole(), ["KTST", "CHARL", "V1.TSV 2", "KFAR"]);
    let active = planning.bench.told.navigator.plan.unwrap().active.unwrap();
    assert_eq!([active.place, active.line], [3, 2]);
    assert_eq!(active.waypoint.unwrap().ident.as_str(), "TSV");
    let line = planning
        .list()
        .lines
        .into_iter()
        .flatten()
        .find_map(|line| {
            let PlanLine::Head(line) = line else {
                return None;
            };
            Some(line.leg)
        });
    assert_eq!(line, Some(Some(LegMark::To)));
    assert_eq!(planning.idents().len(), 5, "the plan itself is whole");
}

#[test]
fn an_airway_is_taken_out_or_another_takes_its_place() {
    let mut planning = Planning::over(&["KTST", "CHARL", "KFAR"]);
    planning.join(1, "TSV");
    planning.show_airway();
    planning.airway(AirwayTouch::Option(AirwayKey::Select));
    planning.touch(Touch::Back);
    planning.airway(AirwayTouch::Choose(AirwayChoice::Exit));
    planning.take("BRAVO");
    planning.airway(AirwayTouch::Load);
    assert_eq!(planning.idents(), ["KTST", "CHARL", "BRAVO", "KFAR"]);
    planning.show_airway();
    planning.airway(AirwayTouch::Option(AirwayKey::Remove));
    planning.plan(PlanTouch::Accept);
    assert_eq!(planning.idents(), ["KTST", "CHARL", "KFAR"]);
    assert_eq!(planning.view().notice, None);
}

/// The display changes the plan while the options of the airway are open at the navigator.
#[test]
fn nothing_is_done_to_an_airway_that_is_no_longer_where_it_stood() {
    for other in [PlanEdit::Remove(0), PlanEdit::Remove(3)] {
        let mut planning = Planning::over(&["KTST", "CHARL", "KFAR"]);
        planning.join(1, "TSV");
        planning.show_airway();
        planning.airway(AirwayTouch::Option(AirwayKey::Remove));
        planning.display(PlanCommand::Edit(other)).unwrap();
        let left: Vec<String> = planning.idents().into_iter().map(str::to_owned).collect();
        let unit = planning.bench.stack.navigator_mut().unwrap();
        let accept = Touch::Plan(PlanTouch::Accept);
        unit.act(Work::Touch(accept)).unwrap();
        planning.step();
        assert_eq!(planning.idents(), left);
    }
}

/// A second hold and a point along the plan stand among the points of the airway.
#[test]
fn a_hold_on_an_airway_stands_among_its_points() {
    let mut planning = Planning::over(&["KTST", "CHARL", "KFAR"]);
    planning.join(1, "TSV");
    let hold = CrewHold {
        inbound_deg: 90.0,
        turn: Side::Right,
        length: Length::Time(60.0),
        cleared_s: None,
    };
    for edit in [PlanEdit::Hold(3, hold), PlanEdit::AlongTrack(3, -2)] {
        planning.display(PlanCommand::Edit(edit)).unwrap();
    }
    planning.step();
    let rows = vec![
        "KTST", "CHARL", "V1.TSV 4", "BRAVO", "TSV -2", "TSV", "TSV", "KFAR",
    ];
    assert_eq!(planning.whole(), rows);
}
