//! What lies on the map of the navigator, lent for one picture. The stack has asked the database for
//! it already, by the rules of the unit.

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::NavPoint;
use sim3x_flight_chart::{airspaces, airways, led_to, points_around, runway_ends};
use sim3x_navigator::{MapSight, WaypointKind};
use sim3x_stack::Stations;
use sim3x_unit_faces::Nearby;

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
    Nearby {
        points: points_around(around, stored),
        main_course,
        extended: runway_ends(around, led_to).collect(),
        airspaces: airspaces(around).collect(),
        airways: airways(around).collect(),
    }
}
