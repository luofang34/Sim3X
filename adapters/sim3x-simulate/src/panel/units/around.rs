//! What lies on the map of the navigator, lent for one picture. The stack has asked the database for
//! it already, by the rules of the unit.

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::NavPoint;
use sim3x_flight_chart::{
    airspace, airspaces, airways, cloud_tops, fuel_rings, grounds, led_to, lightning, metars,
    obstacles, points_around, radar, restrictions, runway_ends, runways, traffic,
};
use sim3x_navigator::{MapSight, TrafficMode, WaypointKind};
use sim3x_stack::{Area, Stations};
use sim3x_unit_faces::{Chosen, Nearby};

/// What the `stations` know around a map with this `sight`, while the navigator of `suite` flies.
pub(super) fn near<'a>(
    stations: &'a Stations,
    suite: &'a Suite,
    sight: &MapSight,
    main_course: &'a dyn Fn(&str) -> Option<f64>,
) -> Nearby<'a> {
    let around = stations.around_map();
    let shows = &sight.shows;
    let stored: &[NavPoint] = if shows.waypoints(WaypointKind::User) {
        &suite.fms.user_points
    } else {
        &[]
    };
    let flown = &suite.fms.navigator.flown;
    let led_to = led_to(flown, suite.nearest_airport.as_ref());
    // Both come from the runways, which are asked for where either is shown.
    let extended = runway_ends(around, led_to).filter(|_| shows.extensions());
    let runways = runways(around).filter(|_| shows.grounds());
    let min_threat = match shows.traffic_mode() {
        TrafficMode::All => 0,
        TrafficMode::AlertsAndAdvisories => 1,
        TrafficMode::AlertsOnly => 2,
    };
    let weather = shows.weather();
    Nearby {
        points: points_around(around, stored),
        main_course,
        extended: extended.collect(),
        runways: runways.collect(),
        grounds: grounds(around).collect(),
        airspaces: airspaces(around).collect(),
        airways: airways(around).collect(),
        obstacles: if shows.obstacles() {
            obstacles(around, suite)
        } else {
            Vec::new()
        },
        traffic: if shows.traffic() {
            traffic(suite, min_threat)
        } else {
            Vec::new()
        },
        metars: if shows.rain() && weather.metar {
            metars(suite)
        } else {
            Vec::new()
        },
        radar: if shows.rain() {
            radar(suite)
        } else {
            Vec::new()
        },
        cloud_tops: if shows.rain() && weather.cloud_tops {
            cloud_tops(suite)
        } else {
            Vec::new()
        },
        lightning: if shows.rain() && weather.lightning {
            lightning(suite)
        } else {
            Vec::new()
        },
        restrictions: if shows.restrictions() {
            restrictions(suite)
        } else {
            Vec::new()
        },
        fuel_rings: if shows.fuel_ring() {
            fuel_rings(suite, shows.fuel_reserve_min())
        } else {
            None
        },
    }
}

/// That `area`, to which the pointer on the map points.
pub(super) fn chosen(area: &Area) -> Chosen<'_> {
    match area {
        Area::Airspace(space) => Chosen::Airspace(airspace(space)),
        Area::HotSpot(part) => Chosen::HotSpot {
            outlines: &part.outlines,
            note: &part.note,
        },
    }
}
