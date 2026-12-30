//! What lies at the pointer on the map of the navigator (190-01004-03 Rev. P, sec. 5.5 and 8.2).

use std::string::String;
use std::vec;

use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::navdata::{Airspace, AirspaceClass, Ident};
use sim3x_lines::{Latitude, Longitude};
use sim3x_navigator::{
    AIRSPACES, DirectTouch, Key as Pressed, MapThing, MapTouch, MapView, PanKey, PanTouch, PanView,
    Spot, Zoom,
};

use super::*;
use crate::Area;

pub(super) fn spot(at: LatLon) -> Spot {
    Spot {
        latitude: Latitude::new(at.lat_deg).unwrap(),
        longitude: Longitude::new(at.lon_deg).unwrap(),
    }
}

/// An airspace four miles round `middle`.
fn space(name: &str, middle: LatLon) -> Airspace {
    let sides = (0..60_u8).map(|side| middle.moved(f64::from(side) * 6.0, 4.0));
    Airspace {
        name: name.to_owned(),
        class: AirspaceClass::Military,
        floor_ft: 0.0,
        ceiling_ft: 2_500.0,
        outline: sides.collect(),
        agency: Some("Approach".to_owned()),
    }
}

impl Planning {
    fn mapping() -> Self {
        Self::new().with_map()
    }

    /// With the map on the screen, whose scale is four miles long.
    pub(super) fn with_map(mut self) -> Self {
        self.touch(Touch::Back);
        self.touch(Touch::Home(HomeKey::Map));
        // With a plan the map has chosen a range itself.
        while self.scale_nm() > 4.0 {
            self.touch(Touch::Map(MapTouch::Zoom(Zoom::In)));
        }
        while self.scale_nm() < 4.0 {
            self.touch(Touch::Map(MapTouch::Zoom(Zoom::Out)));
        }
        self
    }

    /// With the map zoomed back to four miles.
    pub(super) fn zoom_to_four(&mut self) {
        while self.scale_nm() > 4.0 {
            self.touch(Touch::Map(MapTouch::Zoom(Zoom::In)));
        }
        while self.scale_nm() < 4.0 {
            self.touch(Touch::Map(MapTouch::Zoom(Zoom::Out)));
        }
    }

    /// How long the scale of the map is.
    pub(super) fn scale_nm(&self) -> f64 {
        match self.page() {
            PageView::Map(MapView::Shown(page)) => page.range.nautical_miles(),
            page => panic!("{page:?}"),
        }
    }

    /// The place so many miles from the aircraft.
    fn there(&self, course_deg: f64, nm: f64) -> LatLon {
        self.at().moved(course_deg, nm)
    }

    pub(super) fn pan(&mut self, touch: PanTouch) {
        self.touch(Touch::Map(MapTouch::Pan(touch)));
    }

    fn moved(&self) -> PanView {
        match self.page() {
            PageView::Map(MapView::Shown(page)) => page.pan.unwrap(),
            page => panic!("{page:?}"),
        }
    }

    /// How long the scale of the map is.
    /// What the key over the map is for.
    fn pointed(&self) -> String {
        match self.moved().key.unwrap() {
            PanKey::Info(MapThing::Waypoint(waypoint)) => waypoint.ident.as_str().to_owned(),
            PanKey::Info(MapThing::Airspace(sector)) => sector.name.as_str().to_owned(),
            PanKey::Info(MapThing::HotSpot(name)) => name.as_str().to_owned(),
            PanKey::Create => "nothing".to_owned(),
        }
    }

    /// Two intersections and an airspace lie within reach of a pointer ten miles to the north, and
    /// one more intersection does not.
    fn crowded() -> Self {
        let mut planning = Self::mapping();
        for (ident, nm) in [("AAAAA", 10.4), ("BBBBB", 9.2), ("CCCCC", 11.8)] {
            let at = planning.there(0.0, nm);
            let point = NavPoint::new(Ident::new(ident).unwrap(), PointKind::Fix, at);
            planning.world.more.push(point);
        }
        planning.world.airspaces = [("MIDDLE", 10.0), ("BESIDE", 15.0)]
            .map(|(name, nm)| space(name, planning.there(0.0, nm)))
            .to_vec();
        let at = spot(planning.there(0.0, 10.0));
        // The map is moved, so the database is asked again.
        planning.pan(PanTouch::Move(at));
        planning
    }
}

#[test]
fn the_waypoints_come_with_the_nearest_first_and_then_what_lies_over_them() {
    let mut planning = Planning::crowded();
    let here = planning.at();
    let view = planning.moved();
    assert!((view.distance.unwrap().get() - 10.0).abs() < 0.1);
    let variation_deg = planning.bench.suite.flight.variation_deg;
    let course_deg = here.course_deg(planning.there(0.0, 10.0)) - variation_deg;
    let shown_deg = view.bearing.unwrap().direction.get();
    assert!(wrap_180(shown_deg - wrap_360(course_deg)).abs() < 0.5);
    for expected in ["AAAAA", "BBBBB", "MIDDLE", "AAAAA"] {
        assert_eq!(planning.pointed(), expected);
        let chosen = planning.stations.area_at_pointer();
        let chosen = chosen.map(|area| match area {
            Area::Airspace(space) => space.name.as_str(),
            Area::HotSpot(part) => panic!("{part:?}"),
        });
        assert_eq!(chosen, (expected == "MIDDLE").then_some("MIDDLE"));
        planning.pan(PanTouch::Next);
    }
}

/// From five miles on the map has no intersections (table 8-7).
#[test]
fn what_the_map_does_not_show_cannot_be_pointed_at() {
    let mut planning = Planning::crowded();
    planning.touch(Touch::Map(MapTouch::Zoom(Zoom::Out)));
    assert_eq!(planning.pointed(), "MIDDLE");
    assert!(!planning.moved().has_next);
    let clear = spot(planning.there(180.0, 60.0));
    planning.pan(PanTouch::Move(clear));
    assert_eq!(planning.pointed(), "nothing");
}

/// A waypoint of the plan is on the map at every range, also where the database has it no more.
#[test]
fn a_waypoint_of_the_plan_is_found_once() {
    let mut planning = Planning::crowded();
    let at = planning.there(0.0, 10.4);
    let point = planning.world.named("AAAAA", at).remove(0);
    let insert = PlanCommand::Edit(PlanEdit::Insert(0, point.into()));
    planning.display(insert).unwrap();
    planning.pan(PanTouch::Point(spot(at)));
    assert_eq!(planning.pointed(), "AAAAA");
    planning.pan(PanTouch::Next);
    assert_eq!(planning.pointed(), "BBBBB");
    planning.touch(Touch::Map(MapTouch::Zoom(Zoom::Out)));
    planning.pan(PanTouch::Point(spot(at)));
    assert_eq!(planning.pointed(), "AAAAA");
}

/// Sec. 5.5: the place has no name in any database, and is flown to all the same.
#[test]
fn a_place_without_a_name_is_flown_to() {
    let mut planning = Planning::mapping();
    let there = planning.there(200.0, 12.0);
    planning.pan(PanTouch::Point(spot(there)));
    assert_eq!(planning.pointed(), "nothing");
    let unit = planning.bench.stack.navigator_mut().unwrap();
    unit.act(Work::Down(Pressed::DirectTo)).unwrap();
    unit.act(Work::Up(Pressed::DirectTo)).unwrap();
    planning.step();
    planning.touch(Touch::Plan(PlanTouch::Direct(DirectTouch::Activate)));
    let leg = planning.flown().leg.as_ref().unwrap();
    assert_eq!((leg.kind, leg.to.ident()), (LegKind::DirectTo, "MAPWPT"));
    assert!(leg.to.place().unwrap().distance_nm(there) < 0.01);
}

/// The airspaces round the aircraft were asked for before the database had this one, as if it lay
/// too far away for them.
#[test]
fn an_airspace_is_explained_that_only_the_map_has() {
    let mut planning = Planning::crowded();
    planning.touch(Touch::Map(MapTouch::Zoom(Zoom::Out)));
    planning.pan(PanTouch::Thing);
    let unit = planning.bench.stack.navigator().unwrap();
    let asked = unit.asks_airspace().unwrap();
    assert_eq!(asked.name.as_str(), "MIDDLE");
    let known = planning.bench.told.navigator.airspaces.unwrap();
    assert_eq!(known.near, [None; AIRSPACES]);
    let known = known.asked.unwrap();
    assert_eq!(known.sector, asked);
    assert_eq!(known.contact.as_str(), "Approach");
}

/// Sec. 8.7.2. The place where aircraft have strayed is south of the middle of the runway.
#[test]
fn a_hot_spot_comes_before_all_else_that_lies_there() {
    let mut planning = Planning::mapping();
    planning.world.airspaces = vec![space("OVER", FIELD)];
    let at = FIELD.moved(180.0, 400.0 / 6_076.0);
    planning.pan(PanTouch::Move(spot(at)));
    assert_eq!(planning.pointed(), "KTST", "too far away for the ground");
    while planning.scale_nm() > 1.0 {
        planning.touch(Touch::Map(MapTouch::Zoom(Zoom::In)));
    }
    assert_eq!(planning.pointed(), "HS1");
    let Some(Area::HotSpot(part)) = planning.stations.area_at_pointer() else {
        panic!("{:?}", planning.stations.area_at_pointer());
    };
    assert!(part.note.contains("hold line"), "{}", part.note);
    assert!(planning.moved().has_next);
    // Beside it is only what lies further away.
    let beside = FIELD.moved(180.0, 900.0 / 6_076.0);
    planning.pan(PanTouch::Point(spot(beside)));
    assert_ne!(planning.pointed(), "HS1");
}
