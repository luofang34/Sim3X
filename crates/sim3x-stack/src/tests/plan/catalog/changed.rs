//! What the crew changes in a plan of the navigator's memory (190-01004-03 Rev. P, sec. 4.3.7 and
//! 4.3.7.4).

use sim3x_avionics::navdata::ProcedureKind as Kind;
use sim3x_avionics::suite::safe::SafeAltitudes;
use sim3x_navigator::{FlyKey, PlanColumn, ProcedureKind, ProcedureTouch, SelectionKey};

use super::*;

impl Planning {
    /// Touches 'Edit' for the plan in a row of the catalogue.
    pub(in crate::tests::plan) fn open_stored(&mut self, line: usize) {
        self.stored(CatalogTouch::Plan(line));
        self.stored(CatalogTouch::Route(RouteKey::Edit));
    }

    /// Every point in the list of the plan that the crew changes.
    fn changed(&self) -> Vec<String> {
        let catalog = self.bench.told.navigator.catalog.unwrap();
        let rows = catalog.listed.unwrap().plan.rows.into_iter().flatten();
        rows.map(|row| row.ident.as_str().to_owned()).collect()
    }

    /// Touches `key` for the point in a row.
    fn at_point(&mut self, line: usize, key: WaypointKey) {
        self.plan(PlanTouch::Point(line));
        self.plan(PlanTouch::Waypoint(key));
    }
}

#[test]
fn a_plan_in_memory_is_changed_and_the_active_one_stays() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "CHARL"]);
    planning.store();
    planning.open_stored(0);
    let lines = planning.lines();
    let [from, to] = [0, 1].map(|line: usize| lines[line].values);
    assert_eq!(
        from.map(|value| format!("{value:?}").contains("Some")),
        [false; 2]
    );
    assert!((miles(to[1]) - 10.0).abs() < 0.1, "{to:?}");
    assert!(
        lines.iter().all(|line| line.leg.is_none()),
        "nobody flies it"
    );
    planning.at_point(1, WaypointKey::AlongTrack);
    planning.touch(Touch::Digit(3));
    planning.touch(Touch::Enter);
    assert_eq!(planning.changed(), ["ALPHA", "BRAVO -3", "BRAVO", "CHARL"]);
    planning.at_point(1, WaypointKey::Remove);
    planning.plan(PlanTouch::Accept);
    planning.at_point(0, WaypointKey::InsertBefore);
    planning.enter("KTST");
    assert_eq!(planning.changed(), ["KTST", "ALPHA", "BRAVO", "CHARL"]);
    assert_eq!(planning.idents(), ["ALPHA", "BRAVO", "CHARL"]);
    // Its hold as the active plan has one.
    planning.at_point(1, WaypointKey::Hold);
    planning.plan(PlanTouch::Hold(sim3x_navigator::HoldTouch::Load));
    assert_eq!(planning.changed()[2], "ALPHA");
    assert_eq!(planning.idents().len(), 3);
    planning.touch(Touch::Back);
    assert_eq!(planning.plans(), ["KTST / CHARL"]);
}

#[test]
fn a_new_one_is_in_the_list_from_its_first_point_on() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    planning.open_catalog();
    planning.stored(CatalogTouch::Create);
    assert_eq!(planning.changed(), [""; 0]);
    planning.touch(Touch::Back);
    assert_eq!(planning.catalog().used, 0, "it has no point");
    planning.stored(CatalogTouch::Create);
    for ident in ["ALPHA", "CHARL"] {
        planning.plan(PlanTouch::Add);
        planning.enter(ident);
    }
    assert_eq!(planning.changed(), ["ALPHA", "CHARL"]);
    assert_eq!(planning.idents(), ["KTST", "BRAVO"]);
    planning.touch(Touch::Back);
    assert_eq!(planning.plans(), ["ALPHA / CHARL"]);
    planning.route(0, RouteKey::Activate);
    assert_eq!(planning.idents(), ["ALPHA", "CHARL"]);
}

#[test]
fn an_approach_is_loaded_into_it_and_not_into_the_active_one() {
    let mut planning = Planning::with(&["BRAVO", "KTST"]);
    planning.store();
    planning.open_stored(0);
    planning.at_point(1, WaypointKey::LoadProcedure);
    let procedure = |planning: &mut Planning, touch| planning.touch(Touch::Procedures(touch));
    procedure(&mut planning, ProcedureTouch::Kind(ProcedureKind::Approach));
    let select = |key| ProcedureTouch::Selection(key);
    procedure(&mut planning, select(SelectionKey::Procedure));
    procedure(&mut planning, ProcedureTouch::Choose(1));
    let dead = Touch::Procedures(select(SelectionKey::LoadAndActivate));
    let unit = planning.bench.stack.navigator_mut().unwrap();
    assert!(unit.act(Work::Touch(dead)).is_err(), "nobody flies it");
    // So its picture has the key that only loads it.
    procedure(&mut planning, select(SelectionKey::Preview));
    procedure(&mut planning, select(SelectionKey::Load));
    let catalog = planning.bench.stack.stored_plans().unwrap();
    let kept = catalog.plans()[0].plan();
    let approach = kept.procedure(Kind::Approach).unwrap().clone();
    assert!(planning.flown().approach().is_none());
    assert!(planning.changed().len() > 3, "{:?}", planning.changed());
    // The same flown from there is the same approach.
    planning.touch(Touch::Back);
    planning.route(0, RouteKey::Activate);
    let flown = planning.flown().approach().unwrap();
    assert_eq!((&flown.key, &flown.title), (&approach.key, &approach.title));
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::Procedures));
    procedure(&mut planning, ProcedureTouch::Fly(FlyKey::Approach));
}

/// The place where it goes is what counts for which of several is meant.
#[test]
fn a_waypoint_for_it_is_looked_for_beside_it() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    planning.open_catalog();
    planning.stored(CatalogTouch::Create);
    planning.plan(PlanTouch::Add);
    let unit = planning.bench.stack.navigator().unwrap();
    assert!(unit.search().is_none(), "nothing is entered yet");
    let worked = planning.bench.stack.worked_plan(planning.flown());
    assert!(worked.is_none(), "it is new");
    planning.enter("ALPHA");
    let worked = planning.bench.stack.worked_plan(planning.flown());
    assert_eq!(worked.unwrap().legs.len(), 1);
}

/// Sec. 4.3.6. It has nothing of the plan that is flown.
#[test]
fn the_figures_beside_its_points_are_its_own() {
    let columns = [PlanColumn::SafeAltitude, PlanColumn::Enroute];
    let mut planning = Planning::showing(&["KTST", "ALPHA", "CHARL"], columns);
    planning.store();
    planning.display(PlanCommand::ActivateLeg(2)).unwrap();
    planning.open_stored(0);
    let ends = ["KTST", "ALPHA", "CHARL"].map(|ident| planning.world.named(ident, planning.at()));
    let ends = ends.map(|mut found| found.remove(0).at);
    let safe = [0, 1].map(|from: usize| {
        let along = SafeAltitudes::from(ends[from], Some(ends[from + 1]), &planning.world);
        along.route_ft
    });
    assert!(safe[0].is_some(), "the test sees no height");
    // The first leg of the one that is flown lies behind the aircraft, and then it has none.
    for command in [None, Some(PlanCommand::Clear)] {
        if let Some(command) = command {
            planning.display(command).unwrap();
        }
        planning.step();
        let told = planning.legs();
        let heights: Vec<_> = told.iter().map(|leg| leg.safe.map(|ft| ft.get())).collect();
        assert_eq!(heights, [None, safe[0], safe[1]]);
        let has_time = told.iter().any(|leg| leg.enroute.or(leg.until).is_some());
        assert!(!has_time, "nobody flies it");
    }
}
