//! What the databases tell the navigator of the waypoints that it asks for.

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::{AirportCriteria, NavDb, NavPoint, WantedSurface};
use sim3x_avionics::suite::fms::{FlightPlan, Navigation, PlanLeg};
use sim3x_lines::{Direction, Latitude, Longitude, Miles};
use sim3x_navigator::{
    Around, FOUND, Navigator, NearestAirports, Place, Places, Search, SurfaceLimit, Text, Waypoint,
    WaypointKind,
};

use super::kinds::{cut, named_kind, waypoint_kind};
use super::{Here, LIST_NM, NAMES_NM, Stations};

/// Where waypoints are looked for while nobody knows where the aircraft is: one place is as good
/// as another.
const ANYWHERE: LatLon = LatLon::new(0.0, 0.0);
/// How far a point may be from where the unit was told that a waypoint is, nautical miles.
const SAME_NM: f64 = 0.1;

impl Stations {
    /// The answer to what `unit` [looks for](Navigator::search), whose plan `flown` has.
    pub fn places(
        &mut self,
        unit: &Navigator,
        flown: &Navigation,
        db: &dyn NavDb,
    ) -> Option<Places> {
        let search = unit.search()?;
        let here = Here::of(unit);
        let from_here = here.map(|here| here.at);
        let (near, holds_for_nm) = match search {
            Search::Called { around, .. } => (middle(around, &flown.plan).or(from_here), NAMES_NM),
            Search::NearestAirports(_) => (from_here, LIST_NM),
            Search::Chosen(_) => (None, f64::INFINITY),
        };
        let near = near.unwrap_or(ANYWHERE);
        let still_holds = |(since, places): &(LatLon, Places)| {
            places.search == search && since.distance_nm(near) < holds_for_nm
        };
        if !self.places.as_ref().is_some_and(still_holds) {
            let places = match search {
                Search::Called { ident, kind, .. } => {
                    called(search, (ident.as_str(), kind), near, db)
                }
                Search::NearestAirports(wanted) => {
                    let from = from_here.into_iter();
                    let around =
                        from.flat_map(|here| db.nearest_airports(here, &criteria(wanted), FOUND));
                    answer(search, around.filter_map(|airport| place(&airport.point)))
                }
                Search::Chosen(waypoint) => {
                    answer(search, core::iter::once(chosen(waypoint, flown, db)))
                }
            };
            self.places = Some((near, places));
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

/// What the crew wants to see of the nearest airports, in the terms of the database. No setting
/// of the unit leaves private ones out (190-01004-03 Rev. P, sec. 15.4.3). That heliports are not
/// among them is assumed.
fn criteria(wanted: NearestAirports) -> AirportCriteria {
    AirportCriteria {
        surface: match wanted.surface {
            SurfaceLimit::Any => WantedSurface::Any,
            SurfaceLimit::Hard => WantedSurface::HardOnly,
            SurfaceLimit::HardOrSoft => WantedSurface::HardOrSoft,
            SurfaceLimit::Water => WantedSurface::WaterOnly,
        },
        runway_ft: f64::from(wanted.length_ft),
        private: true,
        heliports: false,
    }
}

fn answer(search: Search, mut found: impl Iterator<Item = Place>) -> Places {
    Places {
        search,
        found: core::array::from_fn::<_, FOUND, _>(|_| found.next()),
        predicted: None,
    }
}

fn called(
    search: Search,
    (ident, wanted): (&str, Option<WaypointKind>),
    near: LatLon,
    db: &dyn NavDb,
) -> Places {
    let callable = |point: &&NavPoint| {
        let kind = named_kind(point.kind);
        kind.is_some() && (wanted.is_none() || kind == wanted)
    };
    let begins_so = db.starting_with(ident, near, usize::MAX);
    let offered = begins_so.iter().filter(callable);
    // One that is called so comes before all that are called longer.
    let first = offered.map(|point| point.ident.as_str()).min();
    let named = first.map(|ident| db.named(ident, near)).unwrap_or_default();
    Places {
        predicted: begins_so.iter().filter(callable).find_map(place),
        ..answer(search, named.iter().filter(callable).filter_map(place))
    }
}

/// What is known of `waypoint`: at least that it was chosen.
fn chosen(waypoint: Waypoint, flown: &Navigation, db: &dyn NavDb) -> Place {
    let known = find(waypoint, flown, db);
    let known = known.as_ref();
    Place {
        name: known.map_or(Text::EMPTY, |point| cut(&point.name)),
        region: known.map_or(Text::EMPTY, |point| cut(&point.region)),
        ..bare(waypoint)
    }
}

/// All that is known of `waypoint`. One to which the aircraft flies already is taken from there:
/// the databases do not have the points of the crew and of an approach under their names.
pub(crate) fn find(waypoint: Waypoint, flown: &Navigation, db: &dyn NavDb) -> Option<NavPoint> {
    let at = LatLon::new(waypoint.latitude.get(), waypoint.longitude.get());
    let is_it = |point: &NavPoint| {
        cut(&point.ident) == waypoint.ident
            && waypoint_kind(point.kind) == waypoint.kind
            && point.at.distance_nm(at) < SAME_NM
    };
    let direct = flown.leg.as_ref().and_then(|leg| leg.to.point());
    let mut aboard = flown.plan.points().chain(direct);
    aboard.find(|point| is_it(point)).cloned().or_else(|| {
        let named = db.named(waypoint.ident.as_str(), at);
        named.into_iter().find(is_it)
    })
}

/// `point` as the unit knows a waypoint.
pub(crate) fn waypoint(point: &NavPoint) -> Option<Waypoint> {
    Some(Waypoint {
        ident: cut(&point.ident),
        kind: waypoint_kind(point.kind),
        latitude: Latitude::new(point.at.lat_deg).ok()?,
        longitude: Longitude::new(point.at.lon_deg).ok()?,
    })
}

pub(super) const fn bare(waypoint: Waypoint) -> Place {
    Place {
        waypoint,
        name: Text::EMPTY,
        region: Text::EMPTY,
        distance: None,
        bearing: None,
        ahead: None,
    }
}

/// `point` without the way to it.
pub(super) fn place(point: &NavPoint) -> Option<Place> {
    Some(Place {
        name: cut(&point.name),
        region: cut(&point.region),
        ..bare(waypoint(point)?)
    })
}

/// `place` with the way to it from an aircraft that is `here`.
pub(super) fn seen_from(here: Option<Here>, place: Place) -> Place {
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
