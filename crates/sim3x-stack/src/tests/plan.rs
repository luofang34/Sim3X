//! The one flight plan of the navigator, on its own screen and on the display.

mod airspace;
mod airway;
mod along;
mod catalog;
mod columns;
mod descent;
mod direct;
mod facts;
mod fields;
mod guidance;
mod holds;
mod nearest;
mod parallel;
mod prediction;
mod preview;
mod procedures;
mod settings;
mod sought;
mod stretch;
mod trip;
mod user;

use std::borrow::ToOwned;
use std::vec::Vec;

use sim3x_avionics::demo::{FIELD, VARIATION_DEG, point};
use sim3x_avionics::earth::{LatLon, wrap_180};
use sim3x_avionics::legs::{Length, Side};
use sim3x_avionics::navdata::{NavDb, NavPoint, PointKind};
use sim3x_avionics::suite::fms::{
    CrewHold, LegKind, Navigation, NavigatorCommand, PlanCommand, PlanEdit,
};
use sim3x_navigator::{
    Action as Work, FindKey, HomeKey, LegMark, Notice, PageView, PlanKey, PlanLine, PlanListView,
    PlanPageView, PlanTouch, PlanValue, PointLine, RowKind, Screen, Setup, Touch, View,
    WaypointKey, WaypointKind,
};

use super::*;
use crate::Stations;

/// A navigator whose crew looks at its plan, with the databases it asks.
struct Planning {
    bench: Bench,
    stations: Stations,
    world: World,
}

impl Planning {
    fn new() -> Self {
        let bench = Bench::fitted(&Fitting {
            navigator: Some(Setup::default()),
            ..Fitting::default()
        });
        let mut planning = Self {
            bench,
            stations: Stations::default(),
            world: World::default(),
        };
        planning.touch(Touch::Home(HomeKey::FlightPlan));
        planning
    }

    /// With the crew's flight from the airport to the west.
    fn with(idents: &[&str]) -> Self {
        let mut planning = Self::new();
        for ident in idents {
            let point = planning.world.named(ident, planning.at()).remove(0);
            let end = planning.flown().plan.legs.len();
            planning
                .display(PlanCommand::Edit(PlanEdit::Insert(end, point.into())))
                .unwrap();
        }
        planning.step();
        planning
    }

    fn at(&self) -> LatLon {
        self.bench.readings.navigator.fix.unwrap().at
    }

    /// The plan as the display has it.
    fn flown(&self) -> &Navigation {
        &self.bench.suite.fms.navigator.flown
    }

    fn step(&mut self) {
        let (bench, world) = (&mut self.bench, &self.world);
        bench.stack.work_plan(&mut bench.suite, world);
        let flown = &bench.suite.fms.navigator.flown;
        let unit = bench.stack.navigator().unwrap();
        (bench.told.navigator.answer, _) = self.stations.answer(unit, &flown.plan, world);
        bench.told.navigator.places = self.stations.places(&bench.stack, &bench.suite.fms, world);
        bench.told.navigator.airways = self.stations.airways(unit, world);
        bench.told.navigator.preview = self.stations.preview(&bench.stack, &bench.suite, world);
        bench.told.navigator.safe = self.stations.safe_heights(unit, flown, world);
        bench.told.navigator.legs = self.stations.legs(&bench.stack, &bench.suite, world);
        let clock = bench.told.navigator.clock_utc_s;
        bench.told.navigator.facts = self.stations.facts(unit, &bench.suite.fms, clock, world);
        bench.told.navigator.user = self.stations.user(unit, &bench.suite.fms, world);
        bench.told.navigator.airspaces = self.stations.airspaces(unit, world);
        bench.told.navigator.procedure_answer = self.stations.procedures(unit, world);
        let mut plan = bench.stack.plan(&bench.suite);
        if let Some(plan) = &mut plan {
            self.stations
                .clear_trip(&bench.stack, &bench.suite, plan, world);
        }
        bench.told.navigator.plan = plan;
        bench.told.navigator.catalog = bench.stack.catalog(&bench.suite);
        bench.told.navigator.leg = bench.stack.leg(&bench.suite);
        bench.told.navigator.shared_plans = bench.stack.shared_plans(&bench.suite);
        bench.told.navigator.course_source = bench.stack.course_source(&bench.suite);
        bench.told.navigator.sensors = bench.stack.sensors(&bench.suite);
        bench.told.navigator.variation_deg = Some(bench.suite.flight.variation_deg);
        bench.step();
    }

    fn touch(&mut self, touch: Touch) {
        let unit = self.bench.stack.navigator_mut().unwrap();
        unit.act(Work::Touch(touch)).unwrap();
        self.step();
        self.step();
    }

    fn plan(&mut self, touch: PlanTouch) {
        self.touch(Touch::Plan(touch));
    }

    /// The crew does `command` at the display.
    fn display(&mut self, command: PlanCommand) -> Result<(), Refusal> {
        let command = Command::Navigator(NavigatorCommand::Plan(command));
        let bench = &mut self.bench;
        let (suite, stack) = (&mut bench.suite, &mut bench.stack);
        suite.command_with(command, &self.world, stack)
    }

    fn view(&self) -> View {
        match self.bench.stack.navigator().unwrap().screen() {
            Some(Screen::Page(view)) => view,
            screen => panic!("{screen:?}"),
        }
    }

    fn page(&self) -> PageView {
        self.view().page
    }

    fn list(&self) -> PlanListView {
        match self.page() {
            PageView::Planning(PlanPageView::List(list)) => list,
            page => panic!("{page:?}"),
        }
    }

    fn lines(&self) -> Vec<PointLine> {
        let lines = self.list().lines.into_iter().flatten();
        lines
            .filter_map(|line| match line {
                PlanLine::Point(line) => Some(line),
                PlanLine::Head(_) | PlanLine::Add => None,
            })
            .collect()
    }

    fn idents(&self) -> Vec<&str> {
        let legs = self.flown().plan.legs.iter();
        legs.filter_map(|leg| Some(leg.point()?.ident.as_str()))
            .collect()
    }

    fn enter(&mut self, ident: &str) {
        for sign in ident.chars() {
            self.touch(Touch::Sign(sign));
        }
        self.touch(Touch::Enter);
    }
}

fn magnetic(value: PlanValue) -> f64 {
    match value {
        PlanValue::Angle(Some(angle)) => angle.direction.get(),
        value => panic!("{value:?}"),
    }
}

fn miles(value: PlanValue) -> f64 {
    match value {
        PlanValue::Distance(Some(distance)) => distance.get(),
        value => panic!("{value:?}"),
    }
}

/// How the display writes a course: from magnetic north, which is elsewhere than the true one.
#[test]
fn the_plan_at_the_navigator_is_that_of_the_display_with_the_same_figures() {
    let planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    let list = planning.list();
    assert_eq!(
        list.ends.map(|end| end.as_str().to_owned()),
        ["KTST", "ALPHA"]
    );
    let lines = planning.lines();
    let idents: Vec<_> = lines.iter().map(|line| line.ident.as_str()).collect();
    assert_eq!(idents, ["KTST", "BRAVO", "ALPHA"]);
    assert_eq!(lines[1].name.as_str(), "BRAVO POINT");
    let kinds = lines.iter().map(|line| line.kind);
    let intersection = RowKind::Waypoint(WaypointKind::Intersection);
    let airport = RowKind::Waypoint(WaypointKind::Airport);
    assert_eq!(
        kinds.collect::<Vec<_>>(),
        [airport, intersection, intersection]
    );
    let figures = planning.flown().plan.figures();
    let [track, distance] = lines[2].values;
    let course_deg = figures[2].course_deg.unwrap() - VARIATION_DEG;
    assert!(wrap_180(magnetic(track) - course_deg).abs() < 1e-6);
    assert!((miles(distance) - figures[2].nm.unwrap()).abs() < 1e-6);
    assert!((magnetic(track) - 281.0).abs() < 1.0);
}

#[test]
fn a_waypoint_that_is_added_at_the_navigator_stands_in_the_plan_of_the_display() {
    let mut planning = Planning::new();
    planning.plan(PlanTouch::Add);
    planning.enter("KTST");
    assert_eq!(planning.idents(), ["KTST"]);
    planning.plan(PlanTouch::Add);
    planning.enter("ALPHA");
    planning.plan(PlanTouch::Point(1));
    planning.plan(PlanTouch::Waypoint(WaypointKey::InsertBefore));
    planning.enter("BRAVO");
    assert_eq!(planning.idents(), ["KTST", "BRAVO", "ALPHA"]);
    // All that the databases have of it came with it.
    let added = planning.flown().plan.legs[1].point().unwrap().clone();
    assert_eq!(added, planning.world.named("BRAVO", planning.at())[0]);
    let lines = planning.lines();
    let in_view: Vec<_> = lines.iter().map(|line| line.ident.as_str()).collect();
    assert_eq!(in_view, ["BRAVO", "ALPHA"], "and the key for one more");
}

#[test]
fn a_leg_that_is_activated_or_taken_out_there_is_so_on_both() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    let index = planning.flown().active_index();
    let other = if index == Some(2) { 1 } else { 2 };
    planning.plan(PlanTouch::Point(other));
    planning.plan(PlanTouch::Waypoint(WaypointKey::Activate));
    planning.plan(PlanTouch::Accept);
    assert_eq!(planning.flown().active_index(), Some(other));
    // The list goes along with the leg.
    let mark = |place: usize| {
        let ident = planning.idents()[place];
        let lines = planning.lines();
        let line = lines.iter().find(|line| line.ident.as_str() == ident);
        line.unwrap().leg
    };
    assert_eq!(mark(other), Some(LegMark::To));
    assert_eq!(mark(other - 1), Some(LegMark::From));
    planning.show(1);
    planning.plan(PlanTouch::Waypoint(WaypointKey::Remove));
    planning.plan(PlanTouch::Accept);
    assert_eq!(planning.idents(), ["KTST", "ALPHA"]);
}

#[test]
fn the_whole_plan_is_turned_round_and_taken_away() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    planning.plan(PlanTouch::Menu);
    planning.plan(PlanTouch::Key(PlanKey::Invert));
    assert_eq!(planning.idents(), ["ALPHA", "BRAVO", "KTST"]);
    if !matches!(planning.page(), PageView::Planning(PlanPageView::Menu(_))) {
        planning.plan(PlanTouch::Menu);
    }
    planning.plan(PlanTouch::Key(PlanKey::Delete));
    planning.plan(PlanTouch::Accept);
    assert!(planning.flown().plan.legs.is_empty() && planning.flown().leg.is_none());
    assert!(planning.lines().is_empty());
}

/// The display changes the plan while the options of a point are open at the navigator.
#[test]
fn nothing_is_done_to_a_point_that_is_no_longer_where_it_stood() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    planning.plan(PlanTouch::Point(1));
    planning.plan(PlanTouch::Waypoint(WaypointKey::Remove));
    let gone = PlanCommand::Edit(PlanEdit::Remove(0));
    planning.display(gone).unwrap();
    let unit = planning.bench.stack.navigator_mut().unwrap();
    unit.act(Work::Touch(Touch::Plan(PlanTouch::Accept)))
        .unwrap();
    planning.step();
    assert_eq!(planning.idents(), ["BRAVO", "ALPHA"]);
}

#[test]
fn an_approach_keeps_its_points_and_the_navigator_says_so() {
    let mut planning = Planning::with(&["ALPHA", "KTST"]);
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    let plan = &planning.flown().plan;
    let place = (0..plan.legs.len()).find(|place| plan.is_fixed(*place));
    let before = plan.legs.len();
    planning.show(place.unwrap());
    planning.plan(PlanTouch::Waypoint(WaypointKey::Remove));
    planning.plan(PlanTouch::Accept);
    assert_eq!(planning.flown().plan.legs.len(), before);
    assert_eq!(planning.view().notice, Some(Notice::NotPossible));
}

impl Planning {
    /// Opens the options of the point at `place`.
    fn show(&mut self, place: usize) {
        self.touch(Touch::Drag(-20));
        for _ in 0..20 {
            let count = self.flown().plan.legs.len();
            let ident = self.idents()[place].to_owned();
            let is_hold = self.flown().plan.legs[place].is_hold();
            let is_it = |line: &Option<PlanLine>| match line {
                Some(PlanLine::Point(line)) => {
                    line.ident.as_str().replace(' ', "") == ident
                        && (line.kind == RowKind::Hold) == is_hold
                }
                _ => false,
            };
            if let Some(nth) = self.list().lines.iter().position(is_it) {
                assert!(place < count);
                self.plan(PlanTouch::Point(nth));
                return;
            }
            self.touch(Touch::Drag(1));
        }
        panic!("{place}");
    }
}

#[test]
fn a_hold_has_a_row_of_its_own() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    let hold = CrewHold {
        inbound_deg: 281.0,
        turn: Side::Right,
        length: Length::Time(60.0),
        cleared_s: None,
    };
    let hold = PlanCommand::Edit(PlanEdit::Hold(1, hold));
    planning.display(hold).unwrap();
    planning.step();
    let lines = planning.lines();
    let rows: Vec<_> = lines
        .iter()
        .map(|line| (line.ident.as_str(), line.kind))
        .collect();
    assert!(rows.contains(&("BRAVO", RowKind::Hold)), "{rows:?}");
    let count = planning.flown().plan.legs.len();
    let nth = lines
        .iter()
        .position(|line| line.kind == RowKind::Hold)
        .unwrap();
    planning.plan(PlanTouch::Point(nth));
    planning.plan(PlanTouch::Waypoint(WaypointKey::Remove));
    planning.plan(PlanTouch::Accept);
    assert_eq!(planning.flown().plan.legs.len(), count - 1);
    assert_eq!(planning.idents(), ["KTST", "BRAVO", "ALPHA"]);
}

/// Sec. 5.6: the title has the point, and nothing stands beside those of the plan.
#[test]
fn away_from_the_plan_its_points_have_no_figures() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    let off = point("OFFIX", PointKind::Fix, 180.0, 25.0);
    planning
        .display(PlanCommand::DirectTo(off.into(), None))
        .unwrap();
    planning.step();
    assert_eq!(
        planning.flown().leg.as_ref().unwrap().kind,
        LegKind::DirectTo
    );
    let title = planning.list().direct.unwrap();
    assert_eq!(title.ident.as_str(), "OFFIX");
    for line in planning.lines() {
        assert_eq!(
            line.values,
            [PlanValue::Angle(None), PlanValue::Distance(None)]
        );
        assert_eq!(line.leg, None);
    }
}

/// Sec. 1.12.2: of those that are called alike the nearest comes first, and near is what lies
/// between the points on either side of the new one.
#[test]
fn the_nearest_of_several_waypoints_is_that_beside_the_plan() {
    let twin = |at| NavPoint {
        at,
        ..point("TWINS", PointKind::Fix, 0.0, 0.0)
    };
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    let far = twin(FIELD.moved(280.0, 10.0));
    let close = twin(planning.at().moved(180.0, 2.0));
    assert!(planning.at().distance_nm(far.at) > 5.0);
    planning.world.more = std::vec![close.clone(), far.clone()];
    planning.plan(PlanTouch::Point(1));
    planning.plan(PlanTouch::Waypoint(WaypointKey::InsertBefore));
    for sign in "TW".chars() {
        planning.touch(Touch::Sign(sign));
    }
    let PageView::Planning(PlanPageView::Ident(keypad)) = planning.page() else {
        panic!("{:?}", planning.page());
    };
    let predicted = keypad.predicted.unwrap();
    assert!((predicted.waypoint.longitude.get() - far.at.lon_deg).abs() < 1e-9);
    let here = planning.at();
    let (away_nm, course_deg) = (here.distance_nm(far.at), here.course_deg(far.at));
    assert!((predicted.distance.unwrap().get() - away_nm).abs() < 0.1);
    assert!(wrap_180(predicted.bearing.unwrap().get() - course_deg).abs() < 0.5);
    planning.enter("INS");
    // Both are called so: the crew chooses, and takes the one that is not beside the plan.
    planning.plan(PlanTouch::Found(1));
    assert_eq!(planning.idents(), ["KTST", "TWINS", "BRAVO", "ALPHA"]);
    let taken = planning.flown().plan.legs[1].point().unwrap().at;
    assert!(taken.distance_nm(close.at) < 1e-6);
}

/// 190-01004-03 Rev. P, sec. 3.3.1.3
#[test]
fn the_stations_of_the_plan_stand_in_the_list_of_frequencies_in_its_order() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    let stations = |planning: &Planning| {
        let unit = planning.bench.stack.navigator().unwrap();
        let plan = &planning.flown().plan;
        let (answer, _) = planning
            .stations
            .clone()
            .answer(unit, plan, &planning.world);
        let entries = answer.unwrap().entries.into_iter().flatten();
        entries
            .map(|entry| entry.station.as_str().to_owned())
            .collect::<Vec<_>>()
    };
    for key in [
        Touch::StandbyWindow,
        Touch::Find,
        Touch::FindBy(FindKey::FlightPlan),
    ] {
        planning.touch(key);
    }
    assert_eq!(stations(&planning), ["KTST"], "nobody speaks at the other");
    let range = planning.world.nearest(PointKind::Vor, FIELD, 1).remove(0);
    for (place, point) in [(0, range.clone()), (3, range.clone())] {
        let insert = PlanEdit::Insert(place, point.into());
        planning.display(PlanCommand::Edit(insert)).unwrap();
    }
    assert_eq!(stations(&planning), ["KTST"], "a range has none for speech");
}
