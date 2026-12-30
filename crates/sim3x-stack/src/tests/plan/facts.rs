//! What the databases tell the navigator of a waypoint (190-01004-03 Rev. P, sec. 7).

use std::string::ToString;

use sim3x_navigator::{
    AirportView, InfoKey, InfoTouch, InfoView, Lights, NavAngle, PointView, Traffic,
};

use super::*;

/// Noon of the first of January and of July 2027, seconds since the beginning of 1970.
const WINTER_S: f64 = 1_798_804_800.0;
const SUMMER_S: f64 = 1_814_443_200.0;

impl Planning {
    /// In a country with airports and stations, whose tables tell all there is.
    pub(super) fn abroad() -> Self {
        let mut planning = Self::new();
        planning.world = World::country();
        planning.touch(Touch::Back);
        planning
    }

    fn info(&mut self, touch: InfoTouch) {
        self.touch(Touch::Info(touch));
    }

    /// Looks `ident` up on the page of its `kind`.
    fn look_up(&mut self, ident: &str, kind: WaypointKind) {
        self.touch(Touch::Home(HomeKey::WaypointInfo));
        self.info(InfoTouch::Menu(InfoKey::Kind(kind)));
        self.info(InfoTouch::Waypoint);
        self.enter(ident);
    }

    fn told(&self) -> InfoView {
        match self.page() {
            PageView::Info(view) => view,
            page => panic!("{page:?}"),
        }
    }

    fn point(&self) -> PointView {
        match self.told() {
            InfoView::Point(view) => view,
            view => panic!("{view:?}"),
        }
    }

    fn airport(&self) -> AirportView {
        match self.told() {
            InfoView::Airport(view) => view,
            view => panic!("{view:?}"),
        }
    }

    pub(super) fn named(&self, ident: &str) -> NavPoint {
        self.world.named(ident, self.at()).remove(0)
    }
}

/// Sec. 7.4: also the airport nearest to it, seen from there.
#[test]
fn a_range_is_told_with_what_it_sends_and_the_nearest_airport() {
    let mut planning = Planning::abroad();
    planning.look_up("COL", WaypointKind::Vor);
    let shown = planning.point();
    let (range, here) = (planning.named("COL"), planning.at());
    assert_eq!(shown.name.as_str(), "COLEMAN");
    assert!((shown.distance.unwrap().get() - here.distance_nm(range.at)).abs() < 0.1);
    assert_eq!(shown.what.as_str(), "VOR-DME");
    assert_eq!(shown.class.as_str(), "Low Altitude");
    assert_eq!(shown.city.as_str(), "COLEMAN");
    assert_eq!(shown.khz, Some(113_400));
    assert_eq!(shown.variation_deg, Some(VARIATION_DEG));
    let airport = planning.named("KCOL");
    let nearest = shown.nearest.unwrap();
    assert_eq!(nearest.ident.as_str(), "KCOL");
    let far = range.at.distance_nm(airport.at);
    assert!((nearest.distance.unwrap().get() - far).abs() < 0.01);
    let bearing = nearest.bearing.unwrap();
    assert_eq!(bearing.from, NavAngle::Magnetic);
    let course = range.at.course_deg(airport.at) - VARIATION_DEG;
    assert!(wrap_180(bearing.direction.get() - course).abs() < 0.1);

    planning.info(InfoTouch::Frequency);
    let radio = planning.view().radio;
    assert_eq!(radio.side, sim3x_navigator::Side::Nav);
    assert_eq!(radio.frequencies.standby.to_string(), "113.40");
}

/// Sec. 7.3, 7.5 and 7.6.
#[test]
fn the_other_kinds_are_told_with_what_there_is_of_them() {
    let mut planning = Planning::abroad();
    for (ident, kind, words, khz, nearest) in [
        (
            "GAMMA",
            WaypointKind::Intersection,
            ["", "", "XX", ""],
            None,
            "COL",
        ),
        (
            "VPBRG",
            WaypointKind::Visual,
            ["", "", "XX", ""],
            None,
            "KABL",
        ),
        (
            "FD",
            WaypointKind::Ndb,
            ["", "FORDHAM", "", ""],
            Some(341),
            "KFOR",
        ),
    ] {
        planning.look_up(ident, kind);
        let shown = planning.point();
        let told = [shown.what.as_str(), shown.city.as_str()];
        let told = [told[0], told[1], shown.area.as_str(), shown.class.as_str()];
        assert_eq!(told, words, "{ident}");
        assert_eq!((shown.khz, shown.frequency), (khz, None), "{ident}");
        assert_eq!(shown.nearest.unwrap().ident.as_str(), nearest, "{ident}");
        planning.touch(Touch::Back);
        planning.touch(Touch::Back);
    }
}

/// Nothing that is called so but is of another kind is found.
#[test]
fn the_keypad_finds_only_what_is_of_the_chosen_kind() {
    let mut planning = Planning::abroad();
    let found = |planning: &Planning| match planning.page() {
        PageView::Planning(PlanPageView::Ident(page)) => page.found,
        page => panic!("{page:?}"),
    };
    for (kind, expected) in [
        (WaypointKind::Ndb, None),
        (WaypointKind::Vor, Some(WaypointKind::Vor)),
    ] {
        planning.touch(Touch::Home(HomeKey::WaypointInfo));
        planning.info(InfoTouch::Menu(InfoKey::Kind(kind)));
        planning.info(InfoTouch::Waypoint);
        for sign in "ELM".chars() {
            planning.touch(Touch::Sign(sign));
        }
        let kind = found(&planning).map(|place| place.waypoint.kind);
        assert_eq!(kind, expected);
        for _ in 0..3 {
            planning.touch(Touch::Back);
        }
    }
}

// Sec. 7.2.1.
#[test]
fn an_airport_is_told_with_its_height_its_fuel_and_its_time() {
    let mut planning = Planning::abroad();
    planning.bench.told.navigator.clock_utc_s = Some(WINTER_S);
    planning.look_up("KCOL", WaypointKind::Airport);
    planning.info(InfoTouch::Airport(sim3x_navigator::AirportKey::Info));
    let shown = planning.airport();
    assert_eq!(shown.elevation_ft, Some(36.0));
    assert_eq!(shown.fuel.unwrap().as_str(), "Avgas/Jet");
    assert_eq!(shown.what.as_str(), "Public");
    assert_eq!(shown.city.as_str(), "COL TOWN");
    assert_eq!(shown.ahead_min, Some(-300));
    // Its clocks are put forward in summer.
    planning.touch(Touch::Back);
    planning.touch(Touch::Back);
    planning.touch(Touch::Back);
    planning.bench.told.navigator.clock_utc_s = Some(SUMMER_S);
    planning.look_up("KHAL", WaypointKind::Airport);
    planning.info(InfoTouch::Airport(sim3x_navigator::AirportKey::Info));
    let shown = planning.airport();
    assert_eq!(shown.ahead_min, Some(-240));
    assert_eq!(shown.fuel.unwrap().as_str(), "None");
}

// Sec. 7.2.4 and 7.2.5.
#[test]
fn its_runways_and_frequencies_are_told_as_the_display_has_them() {
    let mut planning = Planning::abroad();
    planning.look_up("KCOL", WaypointKind::Airport);
    planning.info(InfoTouch::Airport(sim3x_navigator::AirportKey::Runways));
    let runway = |planning: &Planning| match planning.told() {
        InfoView::Runway(view) => view.runway,
        view => panic!("{view:?}"),
    };
    let first = runway(&planning);
    assert_eq!(first.size_ft, [9_500.0, 75.0]);
    assert_eq!(first.surface.as_str(), "Hard");
    assert_eq!(first.lights, Lights::FullTime);
    planning.info(InfoTouch::Runway);
    planning.info(InfoTouch::Choose(1));
    let second = runway(&planning);
    assert_eq!(second.size_ft, [5_100.0, 75.0]);
    let known = planning.world.airport("KCOL").unwrap();
    for (runway, known) in [first, second].iter().zip(&known.runways) {
        let ends = [&known.ends[0].ident, &known.ends[1].ident];
        assert_eq!(
            runway.ends.map(|end| end.as_str().to_owned()),
            ends.map(ToOwned::to_owned)
        );
        let right = known.ends.iter().position(|end| end.ident == "31");
        let turns = |nth| {
            if right == Some(nth) {
                Traffic::Right
            } else {
                Traffic::Left
            }
        };
        assert_eq!(runway.traffic, [Some(turns(0)), Some(turns(1))]);
    }

    planning.touch(Touch::Back);
    planning.info(InfoTouch::Airport(sim3x_navigator::AirportKey::Services));
    let InfoView::Services(list) = planning.told() else {
        panic!("{:?}", planning.told());
    };
    let lines: Vec<_> = list.lines.into_iter().flatten().collect();
    let names: Vec<_> = lines.iter().map(|line| line.name.as_str()).collect();
    assert_eq!(names, ["ATIS", "Tower", "Ground"]);
    assert!(lines[1].is_common && !lines[2].is_common);
    let details = lines[1].details.unwrap();
    assert_eq!(
        details.as_str(),
        "Hours 0600-2200",
        "the sign says the rest"
    );
}

/// A flight takes long questions to the databases badly, so the page asks once, when it is opened.
#[test]
fn the_databases_are_asked_when_the_page_is_opened() {
    let mut planning = Planning::abroad();
    let airport = planning.named("KCOL");
    let insert = PlanCommand::Edit(PlanEdit::Insert(0, airport.into()));
    planning.display(insert).unwrap();
    planning.touch(Touch::Home(HomeKey::FlightPlan));
    planning.plan(PlanTouch::Point(0));
    planning.plan(PlanTouch::Waypoint(WaypointKey::Info));
    assert_eq!(planning.point().city.as_str(), "COL TOWN");
    // Databases that do not have it take the place of the others.
    planning.world = World::default();
    planning.step();
    planning.step();
    assert_eq!(planning.point().city.as_str(), "COL TOWN");
    planning.touch(Touch::Back);
    planning.plan(PlanTouch::Waypoint(WaypointKey::Info));
    assert_eq!(planning.point().city.as_str(), "");
}

// Sec. 7.2.9, fig. 7-16.
#[test]
fn nearest_vrps_for_an_airport_come_from_the_database_nearest_first() {
    let mut planning = Planning::abroad();
    let airport = planning.named("KCOL");
    let near = NavPoint::new(
        sim3x_avionics::navdata::Ident::new("VRP1").unwrap(),
        PointKind::VisualPoint,
        airport.at.moved(90.0, 2.0),
    );
    let far = NavPoint::new(
        sim3x_avionics::navdata::Ident::new("VRP2").unwrap(),
        PointKind::VisualPoint,
        airport.at.moved(270.0, 6.0),
    );
    planning.world.more.extend([far, near]);
    planning.look_up("KCOL", WaypointKind::Airport);
    planning.info(InfoTouch::Airport(sim3x_navigator::AirportKey::Vrps));
    let InfoView::Vrps(list) = planning.told() else {
        panic!("{:?}", planning.told());
    };
    let idents: Vec<_> = list
        .lines
        .into_iter()
        .flatten()
        .map(|vrp| vrp.waypoint.ident.as_str().to_owned())
        .collect();
    assert_eq!(list.airport.as_str(), "KCOL");
    assert_eq!(&idents[..2], ["VRP1", "VRP2"]);
}

#[test]
fn the_way_to_a_waypoint_goes_along_with_the_aircraft() {
    let mut planning = Planning::abroad();
    planning.look_up("KCOL", WaypointKind::Airport);
    let before = planning.point().distance.unwrap().get();
    let (from, to) = (planning.at(), planning.named("KCOL").at);
    let fix = planning.bench.readings.navigator.fix.as_mut().unwrap();
    fix.at = from.moved(from.course_deg(to), 5.0);
    for _ in 0..4 {
        planning.step();
    }
    let after = planning.point().distance.unwrap().get();
    assert!((before - after - 5.0).abs() < 0.05, "{before} {after}");
}
