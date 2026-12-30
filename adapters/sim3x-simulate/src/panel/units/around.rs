//! What lies on the map of the navigator, lent for one picture. The stack has asked the database for
//! it already, by the rules of the unit.

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::NavPoint;
use sim3x_flight_chart::{
    airspace, airspaces, airways, grounds, led_to, points_around, runway_ends, runways,
};
use sim3x_navigator::{MapSight, WaypointKind};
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
    let stored: &[NavPoint] = if sight.shows.waypoints(WaypointKind::User) {
        &suite.fms.user_points
    } else {
        &[]
    };
    let flown = &suite.fms.navigator.flown;
    let led_to = led_to(flown, suite.nearest_airport.as_ref());
    // Both come from the runways, which are asked for where either is shown.
    let extended = runway_ends(around, led_to).filter(|_| sight.shows.extensions());
    let runways = runways(around).filter(|_| sight.shows.grounds());
    Nearby {
        points: points_around(around, stored),
        main_course,
        extended: extended.collect(),
        runways: runways.collect(),
        grounds: grounds(around).collect(),
        airspaces: airspaces(around).collect(),
        airways: airways(around).collect(),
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
