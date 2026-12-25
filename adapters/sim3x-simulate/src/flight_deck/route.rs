//! The flight plan as the rest of the simulator has it: names and places.

use sim_avionics_bay::RoutePoint;
use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{NavDb, NavPoint, PointKind};
use sim3x_avionics::suite::fms::{Answer, FlightPlan, NavigatorCommand, PlanCommand};

/// Two points of one name this close are the same, nautical miles.
const SAME_PLACE_NM: f64 = 3.0;

/// The points of the plan `suite` flies.
pub(super) fn entered(suite: &Suite) -> Vec<RoutePoint> {
    let place = |point: &NavPoint| RoutePoint {
        ident: point.ident.clone(),
        latitude_deg: point.at.lat_deg,
        longitude_deg: point.at.lon_deg,
    };
    suite.fms.plan.points().map(place).collect()
}

/// Whether the plan `suite` flies goes through `points`, however whoever offers them writes a
/// place.
pub(super) fn is_in_use(suite: &Suite, points: &[RoutePoint]) -> bool {
    let flown = suite.fms.plan.points();
    let is_same = |(flown, point): (&NavPoint, &RoutePoint)| {
        let at = LatLon::new(point.latitude_deg, point.longitude_deg);
        flown.ident == point.ident && at.distance_nm(flown.at) < SAME_PLACE_NM
    };
    flown.clone().count() == points.len() && flown.zip(points).all(is_same)
}

/// The commands that take back the plan the crew of `suite` has not answered for. It waits
/// at the navigator that steered when it came in.
pub(super) fn withdrawn(suite: &Suite) -> Vec<Command> {
    let ignore = PlanCommand::Answer(Answer::Ignore);
    let (own, navigators) = (&suite.fms.received, &suite.fms.navigator.received);
    let own = own.as_ref().map(|_| Command::Plan(ignore.clone()));
    let navigators = navigators
        .as_ref()
        .map(|_| Command::Navigator(NavigatorCommand::Plan(ignore)));
    own.into_iter().chain(navigators).collect()
}

/// The command that offers the crew a plan through `points`: the database's where it has
/// them, and points of the pilot's own elsewhere.
pub(super) fn offered(points: &[RoutePoint], database: &dyn NavDb) -> Command {
    let planned = |wanted: &RoutePoint| {
        let at = LatLon::new(wanted.latitude_deg, wanted.longitude_deg);
        let known = database.named(&wanted.ident, at);
        let near = |point: &NavPoint| at.distance_nm(point.at) < SAME_PLACE_NM;
        let own = || NavPoint::new(wanted.ident.clone(), PointKind::User, at);
        known.into_iter().find(near).unwrap_or_else(own)
    };
    let plan = FlightPlan::through(points.iter().map(planned));
    Command::Plan(PlanCommand::Receive(Box::new(plan)))
}
