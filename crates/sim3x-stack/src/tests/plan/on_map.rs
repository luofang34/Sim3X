//! The plan of the navigator as its crew changes it on the map (190-01004-03 Rev. P, "Graphically
//! Edit Flight Plan Mode").

use sim3x_avionics::navdata::{AirwayLeg, AirwayLevel, Ident};
use sim3x_navigator::{EditTouch, EditView, MapOverlay, MapTouch, MapView, PanTouch};

use super::pointing::spot;
use super::*;

/// Where the points of the crew's flight lie, and one that is not on it.
const NOWHERE: [f64; 2] = [230.0, 25.0];

fn on_earth([course_deg, nm]: [f64; 2]) -> LatLon {
    FIELD.moved(course_deg, nm)
}

impl Planning {
    /// With the crew's flight along these waypoints, which it changes on the map: that looks at the
    /// middle of the longer leg. Two more intersections lie beside it, MIDDL and, further away and
    /// next to each other, NORTH and NORTB.
    fn editing(idents: &[&str]) -> Self {
        let mut planning = Self::with(idents).with_map();
        for (ident, course_deg, nm) in [
            ("MIDDL", 285.0, 15.0),
            ("NORTH", 300.0, 24.0),
            ("NORTB", 300.0, 24.6),
        ] {
            let at = on_earth([course_deg, nm]);
            let point = NavPoint::new(Ident::new(ident).unwrap(), PointKind::Fix, at);
            planning.world.more.push(point);
        }
        planning.pan(PanTouch::Move(spot(on_earth([270.0, 15.0]))));
        planning.pan(PanTouch::EditPlan);
        planning
    }

    fn graphic(&mut self, touch: EditTouch) {
        self.touch(Touch::Map(MapTouch::Edit(touch)));
    }

    fn place(&self, ident: &str) -> LatLon {
        self.world.named(ident, self.at()).remove(0).at
    }

    /// A finger pulls what lies at the first place to the second one.
    fn pull(&mut self, from: LatLon, to: LatLon) {
        self.graphic(EditTouch::Hold(spot(from)));
        let to = spot(to);
        self.graphic(EditTouch::Pull { to, centre: to });
        self.graphic(EditTouch::Drop);
    }

    /// The names of the plan as it is changed.
    fn names_tried(&self) -> Vec<&str> {
        let legs = &self.tried().plan.legs;
        legs.iter().map(|leg| leg.ident()).collect()
    }

    fn tried(&self) -> &Navigation {
        self.bench.stack.plan_on_map().unwrap().navigation()
    }

    fn goal(&self) -> (LegKind, &str) {
        let leg = self.tried().leg.as_ref().unwrap();
        (leg.kind, leg.to.ident())
    }

    fn edited(&self) -> EditView {
        match self.page() {
            PageView::Map(MapView::Shown(page)) => page.edit.unwrap(),
            page => panic!("{page:?}"),
        }
    }

    fn can_be_done(&self) -> [bool; 2] {
        [self.edited().has_way_back, self.edited().is_changed]
    }
}

/// Between two waypoints that lie one behind the other.
fn between(planning: &Planning, idents: [&str; 2]) -> LatLon {
    let [from, to] = idents.map(|ident| planning.place(ident));
    from.moved(from.course_deg(to), from.distance_nm(to) / 2.0)
}

const FLIGHT: [&str; 3] = ["KTST", "BRAVO", "ALPHA"];

/// Sec. 8.3.3.1.
#[test]
fn a_leg_is_pulled_over_one_more_waypoint() {
    let mut planning = Planning::editing(&FLIGHT);
    assert_eq!(planning.can_be_done(), [false; 2]);
    let middle = between(&planning, ["BRAVO", "ALPHA"]);
    planning.graphic(EditTouch::Hold(spot(middle)));
    let ends = ["BRAVO", "ALPHA"].map(|ident| Some(planning.place(ident)));
    let on_map = planning.bench.stack.plan_on_map().unwrap();
    assert_eq!(on_map.pulled(), ends);
    let north = planning.place("NORTH");
    planning.pull(middle, planning.place("MIDDL"));
    let changed = ["KTST", "BRAVO", "MIDDL", "ALPHA"];
    assert_eq!(planning.names_tried(), changed);
    assert_eq!(planning.can_be_done(), [true; 2]);
    let names = planning.edited().names.map(|name| name.unwrap());
    assert_eq!(names.each_ref().map(|name| name.as_str()), changed);
    assert!(north.distance_nm(middle) > 5.0, "another place");
    // Nothing of it is flown before the crew says so.
    assert_eq!(planning.idents(), FLIGHT);
    planning.graphic(EditTouch::Done);
    assert_eq!(planning.idents(), changed);
    assert_eq!(planning.bench.stack.plan_on_map(), None);
}

/// Sec. 8.3.3: what is put into the leg that is flown is flown to direct.
#[test]
fn a_waypoint_in_the_leg_that_is_flown_is_flown_to_next() {
    let mut planning = Planning::editing(&FLIGHT);
    let is_first = planning.flown().active_index() == Some(1);
    assert!(is_first, "{:?}", planning.flown().leg);
    let middle = between(&planning, ["KTST", "BRAVO"]);
    planning.pull(middle, planning.place("MIDDL"));
    assert_eq!(planning.names_tried(), ["KTST", "MIDDL", "BRAVO", "ALPHA"]);
    assert_eq!(planning.goal(), (LegKind::DirectToPlan(1), "MIDDL"));
    let before = planning.flown().leg.clone();
    planning.step();
    assert_eq!(planning.flown().leg, before);
    planning.graphic(EditTouch::Done);
    let leg = planning.flown().leg.as_ref().unwrap();
    assert_eq!(
        (leg.kind, leg.to.ident()),
        (LegKind::DirectToPlan(1), "MIDDL")
    );
}

/// Sec. 8.3.3.3.
#[test]
fn a_waypoint_that_is_pulled_to_where_nothing_lies_goes_out() {
    let mut planning = Planning::editing(&FLIGHT);
    let bravo = planning.place("BRAVO");
    planning.graphic(EditTouch::Hold(spot(bravo)));
    let ends = ["KTST", "ALPHA"].map(|ident| Some(planning.place(ident)));
    let on_map = planning.bench.stack.plan_on_map().unwrap();
    assert_eq!(on_map.pulled(), ends);
    planning.pull(bravo, on_earth(NOWHERE));
    assert_eq!(planning.names_tried(), ["KTST", "ALPHA"]);
    // A leg between two waypoints is not there without them.
    let middle = between(&planning, ["KTST", "ALPHA"]);
    planning.pull(middle, on_earth(NOWHERE));
    assert_eq!(planning.names_tried(), ["KTST", "ALPHA"]);
}

/// Assumed.
#[test]
fn a_waypoint_that_is_pulled_to_another_gives_way_to_it() {
    let mut planning = Planning::editing(&FLIGHT);
    let bravo = planning.place("BRAVO");
    // As far as the finger moves when it only touches it, nothing is meant.
    planning.pull(bravo, bravo.moved(0.0, 1.0));
    assert_eq!(planning.can_be_done(), [false; 2]);
    planning.pull(bravo, planning.place("MIDDL"));
    assert_eq!(planning.names_tried(), ["KTST", "MIDDL", "ALPHA"]);
    assert_eq!(planning.goal(), (LegKind::DirectToPlan(1), "MIDDL"));
    // To one beside it, of which there is only one then.
    planning.pull(planning.place("MIDDL"), planning.place("ALPHA"));
    assert_eq!(planning.names_tried(), ["KTST", "ALPHA"]);
}

/// Sec. 8.3.3.2.
#[test]
fn a_touch_puts_a_waypoint_at_the_end() {
    let mut planning = Planning::editing(&FLIGHT);
    let there = spot(planning.place("MIDDL"));
    planning.graphic(EditTouch::Enter(there));
    let changed = ["KTST", "BRAVO", "ALPHA", "MIDDL"];
    assert_eq!(planning.names_tried(), changed);
    assert_eq!(planning.goal().0, LegKind::Plan(1));
    // It is there already.
    planning.graphic(EditTouch::Enter(there));
    planning.graphic(EditTouch::Enter(spot(on_earth(NOWHERE))));
    assert_eq!(planning.names_tried(), changed);
    planning.graphic(EditTouch::Undo);
    assert_eq!(planning.names_tried(), FLIGHT);
    assert_eq!(planning.can_be_done(), [false; 2]);
}

/// Sec. 8.3.3.4, and fig. 8-46.
#[test]
fn a_plan_is_made_from_nothing_and_the_crew_says_which_waypoint_it_means() {
    let mut planning = Planning::editing(&[]);
    assert_eq!(planning.edited().names, [None; 4]);
    let there = planning.place("NORTH").moved(180.0, 0.2);
    planning.graphic(EditTouch::Enter(spot(there)));
    assert!(planning.names_tried().is_empty());
    let offered = planning.edited().offered.unwrap();
    let names: Vec<_> = offered.waypoints.iter().flatten().collect();
    let names: Vec<_> = names.iter().map(|it| it.ident.as_str()).collect();
    assert_eq!(names, ["NORTH", "NORTB"]);
    planning.graphic(EditTouch::Choose(1));
    assert_eq!(planning.edited().offered, None);
    assert_eq!(planning.names_tried(), ["NORTB"]);
    planning.graphic(EditTouch::Enter(spot(planning.place("MIDDL"))));
    planning.graphic(EditTouch::Done);
    assert_eq!(planning.idents(), ["NORTB", "MIDDL"]);
}

#[test]
fn a_touch_elsewhere_takes_the_choice_away() {
    let mut planning = Planning::editing(&FLIGHT);
    let there = spot(planning.place("NORTH"));
    planning.graphic(EditTouch::Enter(there));
    assert!(planning.edited().offered.is_some());
    planning.graphic(EditTouch::Enter(spot(on_earth(NOWHERE))));
    assert_eq!(planning.edited().offered, None);
    assert_eq!(planning.can_be_done(), [false; 2]);
}

/// Sec. 8.3.3.1, step 2, and sec. 8.3.3.3.
#[test]
fn a_leg_is_pulled_to_an_airway_and_that_out_again() {
    let mut planning = Planning::editing(&FLIGHT);
    let end = |ident: &str| planning.world.named(ident, FIELD).remove(0);
    planning.world.airways = [AirwayLeg {
        route: "V1".to_owned(),
        level: AirwayLevel::Low,
        ends: ["BRAVO", "TSV"].map(end),
        minimum_ft: None,
    }]
    .into();
    // A new unit has none on its map.
    for touch in [MapTouch::Menu, MapTouch::Overlays] {
        planning.touch(Touch::Map(touch));
    }
    planning.touch(Touch::Map(MapTouch::Overlay(MapOverlay::Airways)));
    planning.touch(Touch::Back);
    planning.touch(Touch::Back);
    let on_airway = between(&planning, ["BRAVO", "TSV"]);
    planning.pull(between(&planning, ["BRAVO", "ALPHA"]), on_airway);
    assert_eq!(planning.names_tried(), ["KTST", "BRAVO", "TSV", "ALPHA"]);
    let plan = &planning.tried().plan;
    let airways = [1, 2, 3].map(|place| plan.airway_at(place));
    assert_eq!(airways, [None, Some("V1"), None]);
    // Along itself it is not pulled.
    planning.pull(on_airway, on_airway.moved(135.0, 3.0));
    assert_eq!(planning.names_tried().len(), 4);
    planning.pull(on_airway, on_earth(NOWHERE));
    assert_eq!(planning.names_tried(), FLIGHT);
}

/// The note in sec. 8.3.3.
#[test]
fn before_a_waypoint_outside_the_plan_none_can_be_put() {
    let mut planning = Planning::editing(&FLIGHT);
    let goal = planning.world.named("MIDDL", planning.at()).remove(0);
    let at = goal.at;
    planning
        .display(PlanCommand::DirectTo(goal.into(), None))
        .unwrap();
    planning.step();
    // Direct-to re-enables auto zoom to fit MIDDL; zoom back to 4 NM and press past
    // the crossing with KTST->BRAVO so only the direct-to leg is within `within_nm`.
    planning.zoom_to_four();
    let leg = planning.flown().leg.as_ref().unwrap();
    assert_eq!(leg.kind, LegKind::DirectTo);
    let from = leg.from.unwrap();
    let along = from.moved(from.course_deg(at), from.distance_nm(at) * 0.8);
    planning.graphic(EditTouch::Hold(spot(along)));
    let on_map = planning.bench.stack.plan_on_map().unwrap();
    assert_eq!(on_map.pulled(), [None; 2]);
}

#[test]
fn the_changes_go_when_another_plan_is_flown() {
    let mut planning = Planning::editing(&FLIGHT);
    planning.graphic(EditTouch::Enter(spot(planning.place("MIDDL"))));
    planning
        .display(PlanCommand::Edit(PlanEdit::Remove(2)))
        .unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.view().notice, Some(Notice::NotPossible));
    assert_eq!(planning.names_tried(), ["KTST", "BRAVO"]);
    assert_eq!(planning.can_be_done(), [false; 2]);
}

#[test]
fn a_crew_that_goes_back_has_changed_nothing() {
    let mut planning = Planning::editing(&FLIGHT);
    planning.graphic(EditTouch::Enter(spot(planning.place("MIDDL"))));
    let before = planning.flown().plan.clone();
    planning.touch(Touch::Back);
    assert_eq!(planning.flown().plan, before);
    assert_eq!(planning.bench.stack.plan_on_map(), None);
}
