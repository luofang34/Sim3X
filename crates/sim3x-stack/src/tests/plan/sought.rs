//! The waypoints that the crew finds without their identifiers (190-01004-03 Rev. P, sec. 4.1).

use std::string::String;

use sim3x_avionics::suite::fms::UserCommand;
use sim3x_navigator::{InfoKey, InfoTouch, SoughtList, SoughtView, WaypointSource};

use super::*;

impl Planning {
    /// The list behind one of the keys, from the keypad for an identifier.
    fn look_in(&mut self, source: WaypointSource, words: &str) -> SoughtList {
        self.plan(PlanTouch::Find);
        self.plan(PlanTouch::FindIn(source));
        if !words.is_empty() {
            self.enter(words);
        }
        self.sought()
    }

    fn sought(&self) -> SoughtList {
        match self.page() {
            PageView::Planning(PlanPageView::Find(SoughtView::List(list))) => list,
            page => panic!("{page:?}"),
        }
    }

    /// All that were found, from the first in view on.
    fn all_found(&mut self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        self.touch(Touch::Drag(-20));
        loop {
            let lines = self.sought().lines.into_iter().flatten();
            let names = lines.map(|line| line.place.waypoint.ident.as_str().to_owned());
            let new: Vec<String> = names.filter(|name| !found.contains(name)).collect();
            if new.is_empty() {
                return found;
            }
            found.extend(new);
            self.touch(Touch::Drag(1));
        }
    }
}

#[test]
fn the_recent_ones_come_with_the_last_first_and_follow_the_display() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    planning.plan(PlanTouch::Add);
    planning.look_in(WaypointSource::Recent, "");
    assert_eq!(planning.all_found(), ["ALPHA", "BRAVO", "KTST"]);
    let again = planning.world.named("KTST", planning.at()).remove(0);
    let end = PlanCommand::Edit(PlanEdit::Insert(3, again.into()));
    planning.display(end).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.all_found(), ["KTST", "ALPHA", "BRAVO"]);
    let first = planning.sought().lines[0].unwrap().place;
    assert_eq!(
        first.name.as_str(),
        planning.world.named("KTST", planning.at())[0].name.as_str()
    );
    let far = planning
        .at()
        .distance_nm(planning.world.named("KTST", planning.at())[0].at);
    assert!((first.distance.unwrap().get() - far).abs() < 0.1);
    planning.plan(PlanTouch::Found(1));
    assert_eq!(
        planning.idents(),
        ["KTST", "BRAVO", "ALPHA", "KTST", "ALPHA"]
    );
}

/// Only airports are found where an airport is wanted.
#[test]
fn a_page_for_airports_finds_airports() {
    let mut planning = Planning::with(&["BRAVO", "KTST", "ALPHA"]);
    planning.touch(Touch::Back);
    planning.info_page(InfoKey::Kind(WaypointKind::Airport));
    for (source, words) in [
        (WaypointSource::Recent, ""),
        (WaypointSource::Plan, ""),
        (WaypointSource::Name, "T"),
    ] {
        planning.touch(Touch::Info(InfoTouch::Waypoint));
        let list = planning.look_in(source, words);
        let kinds = list.lines.into_iter().flatten();
        let kinds: Vec<_> = kinds.map(|line| line.place.waypoint.kind).collect();
        assert!(!kinds.is_empty(), "{source:?}");
        assert!(
            kinds.iter().all(|kind| *kind == WaypointKind::Airport),
            "{kinds:?}"
        );
        planning.plan(PlanTouch::Found(0));
    }
}

/// In the order of the plan, and one to which it comes back only once.
#[test]
fn the_points_of_the_plan_stand_as_it_has_them() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA", "KTST"]);
    planning.plan(PlanTouch::Add);
    planning.look_in(WaypointSource::Plan, "");
    assert_eq!(planning.all_found(), ["KTST", "BRAVO", "ALPHA"]);
    planning
        .display(PlanCommand::Edit(PlanEdit::Remove(1)))
        .unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.all_found(), ["KTST", "ALPHA"]);
}

/// Those of the crew are found however far they are, and the nearest first.
#[test]
fn the_crews_own_stand_with_the_nearest_first() {
    let mut planning = Planning::new();
    let own = |ident, nm| point(ident, PointKind::User, 90.0, nm);
    for (ident, nm) in [("AFAR", 900.0), ("ZNEAR", 5.0), ("MID", 60.0)] {
        let kept = PlanCommand::User(UserCommand::Store(own(ident, nm).into()));
        planning.display(kept).unwrap();
    }
    planning.plan(PlanTouch::Add);
    planning.look_in(WaypointSource::User, "");
    assert_eq!(planning.all_found(), ["ZNEAR", "MID", "AFAR"]);
    planning.touch(Touch::Drag(-20));
    planning.plan(PlanTouch::Found(0));
    assert_eq!(planning.idents(), ["ZNEAR"]);
    assert_eq!(
        *planning.flown().plan.legs[0].point().unwrap(),
        own("ZNEAR", 5.0)
    );
}

#[test]
fn a_part_of_a_name_finds_the_waypoint_with_all_that_is_known_of_it() {
    let mut planning = Planning::new();
    planning.plan(PlanTouch::Add);
    planning.look_in(WaypointSource::Name, "RAVO P");
    assert_eq!(planning.all_found(), ["BRAVO"]);
    planning.touch(Touch::Drag(-20));
    planning.plan(PlanTouch::Found(0));
    let bravo = planning.world.named("BRAVO", planning.at()).remove(0);
    assert_eq!(*planning.flown().plan.legs[0].point().unwrap(), bravo);

    planning.plan(PlanTouch::Add);
    let list = planning.look_in(WaypointSource::Name, "NOWHERE");
    assert!(list.is_empty, "{list:?}");
}

/// The city is the one that an airport serves, and no part of the name of the airport.
#[test]
fn a_part_of_a_city_finds_its_airport() {
    let mut planning = Planning::new();
    planning.plan(PlanTouch::Add);
    planning.look_in(WaypointSource::City, "FAR T");
    assert_eq!(planning.all_found(), ["KFAR"]);
}

/// The databases have the names of towns as well, which are no waypoints.
#[test]
fn a_name_finds_no_town() {
    let mut planning = Planning::abroad();
    let named = planning.world.searching("ABLETON", false, planning.at(), 9);
    let of_kind = |kind| named.iter().find(|point| point.kind == kind).unwrap();
    let town = of_kind(PointKind::City).ident;
    let airport = of_kind(PointKind::Airport).ident;
    assert_ne!(town, airport);
    planning.touch(Touch::Home(HomeKey::FlightPlan));
    planning.plan(PlanTouch::Add);
    planning.look_in(WaypointSource::Name, "ABLETON");
    assert_eq!(planning.all_found(), [airport.as_str()]);
}

#[test]
fn what_a_name_finds_is_sorted_anew_on_the_way() {
    let mut planning = Planning::new();
    planning.plan(PlanTouch::Add);
    planning.look_in(WaypointSource::Name, "POINT");
    let first = |planning: &Planning| planning.sought().lines[0].unwrap().place.waypoint.ident;
    assert_ne!(first(&planning).as_str(), "ALPHA");
    let alpha = planning.world.named("ALPHA", planning.at()).remove(0);
    let fix = planning.bench.readings.navigator.fix.as_mut().unwrap();
    fix.at = alpha.at;
    for _ in 0..3 {
        planning.step();
    }
    assert_eq!(first(&planning).as_str(), "ALPHA");
}

/// The list has the points of the stored plan that is being changed, and not of the one that is
/// flown.
#[test]
fn a_stored_plan_is_searched_while_it_is_changed() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    planning.store();
    planning.display(PlanCommand::Clear).unwrap();
    planning.open_stored(0);
    planning.plan(PlanTouch::Add);
    planning.look_in(WaypointSource::Plan, "");
    assert_eq!(planning.all_found(), ["KTST", "BRAVO"]);
    assert!(planning.idents().is_empty());
}
