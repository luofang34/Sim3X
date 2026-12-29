//! What the databases tell the navigator of what is nearest (190-01004-03 Rev. P, sec. 12).

use std::string::{String, ToString};
use std::vec;

use sim3x_navigator::{
    Filter, Frequency, Listed, NearestKey, NearestList, NearestStations, NearestTouch, NearestView,
    NearestWaypoints,
};

use super::*;

const WEATHER: NearestKey = NearestKey::Waypoints(NearestList::Weather);

const fn kind(kind: WaypointKind) -> NearestKey {
    NearestKey::Waypoints(NearestList::Kind(kind))
}

/// The list behind `key`, in a country with airports and stations.
fn listed(key: NearestKey) -> Planning {
    let mut planning = Planning::abroad();
    planning.open(key);
    planning
}

impl Planning {
    fn open(&mut self, key: NearestKey) {
        self.touch(Touch::Home(HomeKey::Nearest));
        self.touch(Touch::Nearest(NearestTouch::Menu(key)));
    }

    fn near(&self) -> NearestView {
        match self.page() {
            PageView::Nearest(view) => view,
            page => panic!("{page:?}"),
        }
    }

    fn waypoints(&self) -> NearestWaypoints {
        match self.near() {
            NearestView::Waypoints(view) => view,
            view => panic!("{view:?}"),
        }
    }

    fn centres(&self) -> NearestStations {
        match self.near() {
            NearestView::Stations(view) => view,
            view => panic!("{view:?}"),
        }
    }

    /// The identifiers in view.
    fn names(&self) -> Vec<String> {
        let lines = self.waypoints().lines.into_iter().flatten();
        lines
            .map(|line| line.place.waypoint.ident.as_str().to_owned())
            .collect()
    }
}

/// The identifiers of the points of `kind` in the order of their distances.
fn in_order(planning: &Planning, kind: PointKind) -> Vec<String> {
    let points = planning.world.nearest(kind, planning.at(), 3);
    points.iter().map(|point| point.ident.to_string()).collect()
}

/// Sec. 12.2.
#[test]
fn the_nearest_airports_come_with_their_best_approach_and_longest_runway() {
    let mut planning = listed(kind(WaypointKind::Airport));
    assert_eq!(planning.names(), in_order(&planning, PointKind::Airport));
    let [first, ..] = planning.waypoints().lines;
    let field = planning.world.nearest(PointKind::Airport, planning.at(), 1);
    let place = first.unwrap().place;
    let far = planning.at().distance_nm(field[0].at);
    assert!((place.distance.unwrap().get() - far).abs() < 0.1);
    let Listed::Landing { approach, .. } = place.listed else {
        panic!("{place:?}");
    };
    assert_eq!(approach.as_str(), "ILS");
    planning.touch(Touch::Drag(99));
    let lines = planning.waypoints().lines.into_iter().flatten();
    let long = lines
        .filter(|line| line.place.waypoint.ident.as_str() == "KCOL")
        .map(|line| line.place.listed)
        .collect::<Vec<_>>();
    // It has a shorter one across.
    let [Listed::Landing { runway_ft, .. }] = long[..] else {
        panic!("{long:?}");
    };
    assert_eq!(runway_ft, Some(9_500.0));
}

/// Sec. 12.3 to 12.6.
#[test]
fn the_nearest_points_of_each_kind_are_listed_with_what_they_send() {
    for (of, points) in [
        (WaypointKind::Intersection, PointKind::Fix),
        (WaypointKind::Vor, PointKind::Vor),
        (WaypointKind::Visual, PointKind::VisualPoint),
        (WaypointKind::Ndb, PointKind::Ndb),
    ] {
        let planning = listed(kind(of));
        let names = planning.names();
        assert!(!names.is_empty(), "{of:?}");
        assert_eq!(names, in_order(&planning, points));
        let [first, ..] = planning.waypoints().lines;
        let listed = first.unwrap().place.listed;
        let khz = planning.named(&names[0]).khz;
        match listed {
            Listed::Sends(Frequency::Nav(channel), heard) => {
                assert_eq!((of, heard.as_str()), (WaypointKind::Vor, ""));
                assert_eq!(Some(channel.khz()), khz);
            }
            Listed::Beacon(sent) => {
                assert_eq!((of, Some(sent)), (WaypointKind::Ndb, khz));
            }
            other => assert_eq!((other, khz), (Listed::Nothing, None)),
        }
    }
}

/// Fig. 12-5: the part of the world stands under an intersection.
#[test]
fn an_intersection_is_told_with_the_region_it_is_in() {
    let under = |state: &str| {
        let mut planning = Planning::abroad();
        let mut fix = planning.named("FOXEY");
        fix.region = sim3x_avionics::navdata::region(state);
        fix.at = planning.at().moved(90.0, 1.0);
        planning.world.more = vec![fix];
        planning.open(kind(WaypointKind::Intersection));
        let [first, ..] = planning.waypoints().lines;
        first.unwrap().name().to_owned()
    };
    assert_eq!(under("DE"), "NE USA");
    assert_eq!(under("XX"), "XX", "a country without regions");
}

/// Sec. 12: no list has what is further away than 200 NM.
#[test]
fn what_is_too_far_away_is_not_listed() {
    let is_listed = |nm: f64| {
        let mut planning = Planning::abroad();
        let mut range = planning.named("COL");
        range.ident = sim3x_avionics::demo::called("FAR");
        range.at = planning.at().moved(90.0, nm);
        planning.world.more = vec![range];
        planning.open(kind(WaypointKind::Vor));
        planning.touch(Touch::Drag(99));
        planning.names().iter().any(|name| name == "FAR")
    };
    assert_eq!([is_listed(199.0), is_listed(201.0)], [true, false]);
}

/// Sec. 12.11.
#[test]
fn the_weather_that_is_read_out_is_tuned_from_its_list() {
    let mut planning = listed(WEATHER);
    let names = planning.names();
    assert_eq!(names, in_order(&planning, PointKind::Airport));
    let airport = planning.world.airport(&names[0]).unwrap();
    let atis = airport
        .frequencies
        .iter()
        .find(|given| given.is_automatic());
    let khz = atis.unwrap().khz;
    let [first, ..] = planning.waypoints().lines;
    let Listed::Sends(frequency, heard) = first.unwrap().place.listed else {
        panic!("{first:?}");
    };
    assert_eq!((frequency.khz(), heard.as_str()), (khz, "ATIS"));
    planning.touch(Touch::Nearest(NearestTouch::Frequency(0)));
    let radios = planning.bench.stack.navigator().unwrap().memory().radios;
    assert_eq!(radios.com.channels.standby.khz(), khz);
}

/// Sec. 12.9 and 12.10.
#[test]
fn the_nearest_centre_and_flight_service_are_listed_with_a_frequency() {
    for (filter, ident, khz) in [
        (Filter::Centres, "ZXX", 132_550),
        (Filter::FlightServices, "XFS", 122_200),
    ] {
        let planning = listed(NearestKey::Stations(filter));
        let [first, second, _] = planning.centres().lines;
        let first = first.unwrap();
        assert_eq!(first.entry.station.as_str(), ident);
        assert_eq!(first.frequency().map(Frequency::khz), Some(khz));
        assert_eq!(second, None);
    }
}
