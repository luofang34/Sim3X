//! What the databases tell the navigator of the waypoints that it asks for.

use alloc::vec::Vec;

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::{Ident, NavDb, NavPoint, PointKind};
use sim3x_avionics::suite::fms::{FlightPlan, Fms, PlanLeg};
use sim3x_lines::{Direction, Latitude, Longitude, Miles};
use sim3x_navigator::{Around, FOUND, Listed, Place, Places, Search, Text, Waypoint, WaypointKind};

use super::kinds::{cut, named_kind, waypoint_kind};
use super::nearest;
use super::own::{self, own_place};
use super::sought;
use super::{Here, LIST_NM, NAMES_NM, Stations};
use crate::Stack;

/// Where waypoints are looked for while nobody knows where the aircraft is: one place is as good
/// as another.
const ANYWHERE: LatLon = LatLon::new(0.0, 0.0);
/// How far a point may be from where the unit was told that a waypoint is, nautical miles.
pub(super) const SAME_NM: f64 = 0.1;

impl Stations {
    /// The answer to what the navigator in `stack`
    /// [looks for](sim3x_navigator::Navigator::search), whose plan and the waypoints of the crew
    /// `fms` has.
    pub(crate) fn places(&mut self, stack: &Stack, fms: &Fms, db: &dyn NavDb) -> Option<Places> {
        let unit = stack.navigator()?;
        let search = unit.search()?;
        self.follow_own(&fms.user_points);
        let plan = stack.worked_plan(&fms.navigator.flown);
        let here = Here::of(unit);
        let from_here = here.map(|here| here.at);
        let (near, holds_for_nm) = match search {
            Search::Called { around, .. } => {
                let around = plan.and_then(|plan| middle(around, plan));
                (around.or(from_here), NAMES_NM)
            }
            Search::NearestAirports(_)
            | Search::NearestHeliports(_)
            | Search::Nearest(_)
            | Search::NearestWeather => (from_here, LIST_NM),
            Search::Sought(sought) => {
                self.follow_aboard(&sought::aboard(sought.source, plan, fms));
                (from_here, sought::holds_for_nm(sought.source))
            }
            Search::Chosen(_) => (None, f64::INFINITY),
        };
        let near = near.unwrap_or(ANYWHERE);
        let still_holds = |(since, places): &(LatLon, Places)| {
            places.search == search && since.distance_nm(near) < holds_for_nm
        };
        if !self.places.as_ref().is_some_and(still_holds) {
            let places = self.look(search, (near, from_here), fms, db);
            self.places = Some((near, places));
        }
        let (_, mut places) = self.places?;
        for place in places.found.iter_mut().chain([&mut places.predicted]) {
            *place = place.map(|place| seen_from(here, place));
        }
        Some(places)
    }

    /// Asks the databases for what the navigator looks for, `near` a place.
    fn look(
        &self,
        search: Search,
        (near, from_here): (LatLon, Option<LatLon>),
        fms: &Fms,
        db: &dyn NavDb,
    ) -> Places {
        match search {
            Search::Called { ident, kind, .. } => {
                let asked = (ident.as_str(), kind);
                called(search, asked, near, (&fms.user_points, db))
            }
            Search::NearestAirports(wanted) => {
                let own = &fms.user_points;
                let airports = from_here.map(|here| nearest::airports(here, wanted, own, db));
                answer(search, airports.into_iter().flatten())
            }
            Search::NearestHeliports(wanted) => {
                let pads = from_here.map(|here| nearest::heliports(here, wanted, db));
                answer(search, pads.into_iter().flatten())
            }
            Search::Nearest(WaypointKind::User) => {
                let points = from_here.map(|here| own::near(here, &fms.user_points));
                let points = points.into_iter().flatten();
                answer(search, points.filter_map(|(_, point)| own_place(point, db)))
            }
            Search::Nearest(kind) => {
                let points = from_here.map(|here| nearest::points(here, kind, db));
                answer(search, points.into_iter().flatten())
            }
            Search::NearestWeather => {
                let reports = from_here.map(|here| nearest::weather(here, db));
                answer(search, reports.into_iter().flatten())
            }
            Search::Sought(sought) => {
                let points = (&*self.aboard, &*fms.user_points);
                answer(search, sought::places(&sought, near, points, db))
            }
            Search::Chosen(waypoint) => answer(search, core::iter::once(chosen(waypoint, fms, db))),
        }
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
    (own, db): (&[NavPoint], &dyn NavDb),
) -> Places {
    let callable = |point: &NavPoint| {
        let kind = named_kind(point.kind);
        kind.is_some() && (wanted.is_none() || kind == wanted)
    };
    // Those of the databases come with the nearest first.
    let with_own = |mut found: Vec<NavPoint>, is_it: &dyn Fn(&str) -> bool| {
        found.extend(own.iter().filter(|point| is_it(&point.ident)).cloned());
        found.retain(callable);
        let away = |point: &NavPoint| near.distance_nm(point.at);
        found.sort_by(|one, other| away(one).total_cmp(&away(other)));
        found
    };
    let begins_so = db.starting_with(ident, near, usize::MAX);
    let begins_so = with_own(begins_so, &|name| name.starts_with(ident));
    // One that is called so comes before all that are called longer.
    let first = begins_so.iter().map(|point| point.ident.as_str()).min();
    let named = first.map(|first| with_own(db.named(first, near), &|name| name == first));
    let named = named.unwrap_or_default();
    Places {
        predicted: begins_so.first().and_then(|point| described(point, db)),
        ..answer(
            search,
            named.iter().filter_map(|point| described(point, db)),
        )
    }
}

/// `point` with what the pages tell of it besides its identifier.
pub(super) fn described(point: &NavPoint, db: &dyn NavDb) -> Option<Place> {
    match point.kind {
        PointKind::User => own_place(point, db),
        _ => place(point),
    }
}

/// What is known of `waypoint`: at least that it was chosen.
fn chosen(waypoint: Waypoint, fms: &Fms, db: &dyn NavDb) -> Place {
    let known = find(waypoint, &fms.navigator.flown.plan, fms, db);
    let known = known.and_then(|point| described(&point, db));
    Place {
        waypoint,
        ..known.unwrap_or_else(|| bare(waypoint))
    }
}

/// All that is known of `waypoint`. One that is in `plan`, in the one that is flown or among those of
/// the crew, which `fms` has, is taken from there: the databases do not have the points of the crew
/// and of an approach under their names.
pub(crate) fn find(
    waypoint: Waypoint,
    plan: &FlightPlan,
    fms: &Fms,
    db: &dyn NavDb,
) -> Option<NavPoint> {
    let flown = &fms.navigator.flown;
    let at = LatLon::new(waypoint.latitude.get(), waypoint.longitude.get());
    let is_it = |point: &NavPoint| {
        cut(&point.ident) == waypoint.ident
            && waypoint_kind(point.kind) == waypoint.kind
            && point.at.distance_nm(at) < SAME_NM
    };
    let direct = flown.leg.as_ref().and_then(|leg| leg.to.point());
    let planned = plan.points().chain(flown.plan.points()).chain(direct);
    let mut aboard = planned.chain(&fms.user_points);
    aboard.find(|point| is_it(point)).cloned().or_else(|| {
        let named = db.named(waypoint.ident.as_str(), at);
        named.into_iter().find(is_it).or_else(|| on_map(waypoint))
    })
}

/// A place on the map to which the crew has pointed (sec. 5.5): nobody but the unit knows it.
fn on_map(waypoint: Waypoint) -> Option<NavPoint> {
    let is_it = waypoint.kind == WaypointKind::User && waypoint.ident.as_str() == Waypoint::ON_MAP;
    let ident = Ident::new(Waypoint::ON_MAP).ok().filter(|_| is_it)?;
    let at = LatLon::new(waypoint.latitude.get(), waypoint.longitude.get());
    Some(NavPoint::new(ident, PointKind::User, at))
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
        listed: Listed::Nothing,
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
