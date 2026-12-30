//! What the navigator is told of the waypoints of the crew (190-01004-03 Rev. P, sec. 7.7, 7.8 and
//! 12.7), and where one lies that the crew is making.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::vec::Vec;

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::{NavDb, NavPoint, PointKind};
use sim3x_avionics::regions;
use sim3x_avionics::suite::Suite;
use sim3x_avionics::suite::fms::{Fms, MAX_USER};
use sim3x_lines::{Direction, Latitude, Longitude, Miles};
use sim3x_navigator::{
    DraftPlace, FOUND, NEAREST_NM, Navigator, Place, PlaceParts, PlacedBy, PointName, Reference,
    Spot, Text, USER_ROWS, UserAnswer, UserSearch, UserStore, Waypoint,
};

use super::kinds::cut;
use super::places::{place, seen_from, waypoint};
use super::{Here, Stations};
use crate::Stack;

/// Among how many ranges the second one is looked for whose radial tells the place with that of
/// the nearest, and how well the two have to cross, as the sine of the angle between them. Both
/// are assumed.
const RANGES: usize = 12;
const CROSS_WELL: f64 = 0.5;

impl Stack {
    /// How many waypoints of the crew the navigator has, and how many it can have. They are those
    /// of the display.
    #[must_use]
    pub fn user_store(&self, suite: &Suite) -> Option<UserStore> {
        self.navigator()?;
        Some(UserStore {
            count: suite.fms.user_points.len(),
            room: MAX_USER,
        })
    }
}

impl Stations {
    /// The answer to what `unit` [wants to know](Navigator::asks_user) of the waypoints of the crew,
    /// which `fms` has.
    pub(crate) fn user(
        &mut self,
        unit: &Navigator,
        fms: &Fms,
        db: &dyn NavDb,
    ) -> Option<UserAnswer> {
        let Some(search) = unit.asks_user() else {
            self.user = None;
            return None;
        };
        self.follow_own(&fms.user_points);
        let known = self.user.filter(|answer| answer.search == search);
        let mut answer = known.unwrap_or_else(|| answer(search, fms, db));
        self.user = Some(answer);
        let here = Here::of(unit);
        for row in &mut answer.rows {
            *row = row.map(|place| seen_from(here, place));
        }
        Some(answer)
    }

    /// Forgets what was told of the crew's waypoints once they are no longer `points`: they can be
    /// changed at the display as well.
    pub(super) fn follow_own(&mut self, points: &[NavPoint]) {
        if self.own != points {
            points.clone_into(&mut self.own);
            (self.user, self.places, self.facts) = (None, None, None);
        }
    }
}

fn answer(search: UserSearch, fms: &Fms, db: &dyn NavDb) -> UserAnswer {
    let points = &fms.user_points;
    let name = |point: &NavPoint| cut(&point.ident);
    let nothing = UserAnswer {
        search,
        ends: [PointName::EMPTY; 2],
        rows: [None; USER_ROWS],
        free: PointName::EMPTY,
        is_taken: false,
        spot: None,
        area: Text::EMPTY,
        parts: None,
    };
    match search {
        UserSearch::List(from) => {
            let mut sorted: Vec<&NavPoint> = points.iter().collect();
            sorted.sort_by(|one, other| one.ident.as_str().cmp(other.ident.as_str()));
            let end =
                |point: Option<&&NavPoint>| point.map_or(PointName::EMPTY, |point| name(point));
            let mut rows = sorted.iter().skip(from).map(|point| own_place(point, db));
            UserAnswer {
                ends: [end(sorted.first()), end(sorted.last())],
                rows: core::array::from_fn(|_| rows.next().flatten()),
                ..nothing
            }
        }
        UserSearch::Draft(called, draft) => {
            let at = place_of(&draft, db);
            UserAnswer {
                free: cut(&fms.free_name()),
                is_taken: called
                    .is_some_and(|called| points.iter().any(|kept| name(kept) == called)),
                spot: at.and_then(spot),
                area: at.map_or(Text::EMPTY, |at| area(at, db)),
                parts: Some(draft.before.map_or(PlaceParts::NONE, |before| {
                    parts(draft.by, before, draft.north_deg, db)
                })),
                ..nothing
            }
        }
    }
}

/// The part of the world in which `at` lies: that of the nearest airport, which is assumed.
fn area(at: LatLon, db: &dyn NavDb) -> Text<16> {
    let airports = db.nearest(PointKind::Airport, at, 1);
    airports.first().map_or(Text::EMPTY, |airport| {
        let state = &airport.region;
        cut(regions::region(state, at).unwrap_or(state))
    })
}

fn spot(at: LatLon) -> Option<Spot> {
    Some(Spot {
        latitude: Latitude::new(at.lat_deg).ok()?,
        longitude: Longitude::new(at.lon_deg).ok()?,
    })
}

pub(super) const fn place_on_earth(spot: &Spot) -> LatLon {
    LatLon::new(spot.latitude.get(), spot.longitude.get())
}

/// Where a waypoint lies that the crew tells so. None if a part is missing or two radials do not
/// meet.
pub(crate) fn place_of(draft: &DraftPlace, db: &dyn NavDb) -> Option<LatLon> {
    let Some(entered) = &draft.entered else {
        return draft.before.as_ref().map(place_on_earth);
    };
    let radial = |from: &Option<Waypoint>, radial: &Option<Direction>| {
        let from = from.as_ref()?;
        let from = LatLon::new(from.latitude.get(), from.longitude.get());
        Some((
            from,
            radial.as_ref()?.get() + north(from, draft.north_deg, db),
        ))
    };
    let ([first, second], [on_first, on_second]) = (&entered.from, &entered.radials);
    match draft.by {
        PlacedBy::Spot => entered.spot.as_ref().map(place_on_earth),
        PlacedBy::Distance => {
            let (from, course_deg) = radial(first, on_first)?;
            Some(from.moved(course_deg, entered.distance?.get()))
        }
        PlacedBy::Radials => {
            let (from, course_deg) = radial(first, on_first)?;
            let (other, other_deg) = radial(second, on_second)?;
            from.crossing(course_deg, other, other_deg)
        }
    }
}

/// How far to the east of the true north the one lies from which a radial `from` there is counted.
fn north(from: LatLon, north_deg: Option<f64>, db: &dyn NavDb) -> f64 {
    north_deg.unwrap_or_else(|| db.variation_deg(from))
}

/// The place `before`, told in that way from the ranges nearest to it.
fn parts(by: PlacedBy, before: Spot, north_deg: Option<f64>, db: &dyn NavDb) -> PlaceParts {
    let at = place_on_earth(&before);
    let count = match by {
        PlacedBy::Spot => 0,
        PlacedBy::Distance => 1,
        PlacedBy::Radials => RANGES,
    };
    let ranges = if count > 0 {
        db.nearest(PointKind::Vor, at, count)
    } else {
        Vec::new()
    };
    let first = ranges.first();
    let second = first.and_then(|first| crossing_best(first, &ranges, at));
    let told = [first, second];
    let radial = |range: &NavPoint| {
        let north_deg = north(range.at, north_deg, db);
        Direction::new(wrap_360(range.at.course_deg(at) - north_deg)).ok()
    };
    PlaceParts {
        from: told.map(|range| range.and_then(waypoint)),
        radials: told.map(|range| range.and_then(radial)),
        distance: first.and_then(|range| Miles::new(range.at.distance_nm(at)).ok()),
        spot: (by == PlacedBy::Spot).then_some(before),
    }
}

/// The nearest of `ranges` whose radial through `at` crosses that of `first` well, or the one whose
/// radial does it best.
fn crossing_best<'a>(first: &NavPoint, ranges: &'a [NavPoint], at: LatLon) -> Option<&'a NavPoint> {
    let course_deg = at.course_deg(first.at);
    let sine = |range: &NavPoint| {
        let angle_deg = at.course_deg(range.at) - course_deg;
        libm::fabs(libm::sin(angle_deg.to_radians()))
    };
    let others = || ranges.iter().filter(|range| range.at != first.at);
    let well = others().find(|range| sine(range) >= CROSS_WELL);
    well.or_else(|| others().max_by(|one, other| sine(one).total_cmp(&sine(other))))
}

/// The range nearest to a waypoint `at` that place, and the way to it from there (fig. 7-21).
pub(super) fn reference(at: LatLon, db: &dyn NavDb) -> Option<Reference> {
    let ranges = db.nearest(PointKind::Vor, at, 1);
    let range = ranges.first()?;
    Some(Reference {
        waypoint: waypoint(range)?,
        bearing: Direction::new(wrap_360(range.at.course_deg(at))).ok()?,
        distance: Miles::new(range.at.distance_nm(at)).ok()?,
        variation_deg: db.variation_deg(range.at),
    })
}

/// A waypoint of the crew. Under one without a comment stands where it is, told from the nearest
/// range (fig. 7-21): the display has no comment for it.
pub(super) fn own_place(point: &NavPoint, db: &dyn NavDb) -> Option<Place> {
    let known = place(point)?;
    if !known.name.is_empty() {
        return Some(known);
    }
    let told = reference(point.at, db).map(|from| told_from(&from));
    Some(Place {
        name: told.unwrap_or(Text::EMPTY),
        ..known
    })
}

/// The range, the radial and the miles in a row.
fn told_from(from: &Reference) -> Text<24> {
    let radial_deg = wrap_360(from.bearing.get() - from.variation_deg);
    // The north is written 360.
    let radial_deg = match format!("{radial_deg:03.0}").as_str() {
        "000" => 360.0,
        _ => radial_deg,
    };
    let (ident, miles) = (from.waypoint.ident.as_str(), from.distance.get());
    cut(&format!("{ident}{radial_deg:03.0} / {miles:.0}"))
}

/// Those of `points` nearest to `here`, not further than the unit looks for them.
pub(super) fn near<'a>(
    here: LatLon,
    points: impl IntoIterator<Item = &'a NavPoint>,
) -> impl Iterator<Item = (f64, &'a NavPoint)> {
    let away = points
        .into_iter()
        .map(|point| (here.distance_nm(point.at), point));
    let mut near: Vec<(f64, &NavPoint)> =
        away.filter(|(away_nm, _)| *away_nm <= NEAREST_NM).collect();
    near.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    near.into_iter().take(FOUND)
}
