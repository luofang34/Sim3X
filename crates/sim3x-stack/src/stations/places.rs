//! What the databases tell the navigator of the waypoints that are called as it asks.

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::{NavDb, NavPoint};
use sim3x_avionics::suite::fms::{FlightPlan, PlanLeg};
use sim3x_lines::{Direction, Latitude, Longitude, Miles};
use sim3x_navigator::{Around, FOUND, Navigator, Place, Places, Search, Waypoint};

use super::kinds::{cut, waypoint_kind};
use super::{Here, NAMES_NM, Stations};

/// Where waypoints are looked for while nobody knows where the aircraft is: one place is as good
/// as another.
const ANYWHERE: LatLon = LatLon::new(0.0, 0.0);

impl Stations {
    /// The answer to what `unit` [looks for](Navigator::search), for a crew that works on `plan`.
    pub fn places(
        &mut self,
        unit: &Navigator,
        plan: &FlightPlan,
        db: &dyn NavDb,
    ) -> Option<Places> {
        let search = unit.search()?;
        let here = Here::of(unit);
        let near = middle(search.around, plan)
            .or(here.map(|here| here.at))
            .unwrap_or(ANYWHERE);
        let still_holds = |(since, places): &(LatLon, Places)| {
            places.search == search && since.distance_nm(near) < NAMES_NM
        };
        if !self.places.as_ref().is_some_and(still_holds) {
            self.places = Some((near, look_up(search, near, db)));
        }
        let (_, mut places) = self.places?;
        for place in places.found.iter_mut().chain([&mut places.predicted]) {
            *place = place.map(|place| seen_from(here, place));
        }
        Some(places)
    }
}

/// The place in `plan` round which a waypoint is looked for. None where it is the aircraft.
fn middle(around: Around, plan: &FlightPlan) -> Option<LatLon> {
    let Around::Before(place) = around else {
        return None;
    };
    let at = |place: usize| plan.legs.get(place).and_then(PlanLeg::place);
    let before = place.checked_sub(1).and_then(at);
    match (before, at(place)) {
        (Some(from), Some(to)) => Some(from.moved(from.course_deg(to), from.distance_nm(to) / 2.0)),
        (from, to) => from.or(to),
    }
}

fn look_up(search: Search, near: LatLon, db: &dyn NavDb) -> Places {
    let begins_so = db.starting_with(search.ident.as_str(), near, usize::MAX);
    let offered = begins_so
        .iter()
        .filter(|point| waypoint_kind(point.kind).is_some());
    // One that is called so comes before all that are called longer.
    let first = offered.map(|point| point.ident.as_str()).min();
    let named = first.map(|ident| db.named(ident, near)).unwrap_or_default();
    let mut found = named.iter().filter_map(place);
    Places {
        search,
        found: core::array::from_fn::<_, FOUND, _>(|_| found.next()),
        predicted: begins_so.iter().find_map(place),
    }
}

/// `point` without the way to it.
fn place(point: &NavPoint) -> Option<Place> {
    Some(Place {
        waypoint: Waypoint {
            ident: cut(&point.ident),
            kind: waypoint_kind(point.kind)?,
            latitude: Latitude::new(point.at.lat_deg).ok()?,
            longitude: Longitude::new(point.at.lon_deg).ok()?,
        },
        name: cut(&point.name),
        region: cut(&point.region),
        distance: None,
        bearing: None,
        ahead: None,
    })
}

/// `place` with the way to it from an aircraft that is `here`.
fn seen_from(here: Option<Here>, place: Place) -> Place {
    let Some(here) = here else {
        return place;
    };
    let waypoint = &place.waypoint;
    let at = LatLon::new(waypoint.latitude.get(), waypoint.longitude.get());
    let course_deg = here.at.course_deg(at);
    let direction = |deg: f64| Direction::new(wrap_360(deg)).ok();
    Place {
        distance: Miles::new(here.at.distance_nm(at)).ok(),
        bearing: direction(course_deg),
        ahead: here
            .track_deg
            .and_then(|track_deg| direction(course_deg - track_deg)),
        ..place
    }
}
