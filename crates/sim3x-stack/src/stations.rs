//! What the databases tell the navigator of the stations around it.

mod airspaces;
mod airways;
mod facts;
mod heights;
mod kinds;
mod legs;
mod map;
mod nearest;
mod own;
mod page;
mod places;
mod procedures;
mod second;
mod sought;

use alloc::vec::Vec;

use sim3x_avionics::earth::{LatLon, wrap_180, wrap_360};
use sim3x_avionics::navdata::{Airport, AirportFrequency, Ident, NavDb, NavPoint, PointKind};
use sim3x_avionics::suite::fms::FlightPlan;
use sim3x_lines::{ComChannel, Direction, Miles, NavChannel, StationIdent};
use sim3x_navigator::{
    AirwayList, AirwayRow, Answer, ENTRIES, Entry, Facts, Filter, Found, Frequency, LegsAsked,
    Navigator, Offer, Places, Query, Side, UserAnswer, Waypoint,
};

use crate::preview::{KeptMap, Looked};
use heights::{Along, Heights};
use kinds::{kind, notes};
use legs::Cleared;
pub use map::{Area, MapRules};
pub use second::SecondStations;

pub(crate) use kinds::{cut, waypoint_kind};
pub(crate) use own::{place_of, place_on_earth};
pub(crate) use places::{find, waypoint};

/// How many of the nearest airports are looked at for a list. Not every one has a frequency.
const AIRPORTS: usize = 2 * ENTRIES;
/// How many of each kind are looked at for the station under a frequency.
const AROUND: usize = 25;
/// How far the aircraft goes before a list is asked for again, nautical miles: the last figure
/// of a distance changes by then.
const LIST_NM: f64 = 0.1;
/// How far its track turns before that, degrees.
const LIST_DEG: f64 = 5.0;
/// How far the aircraft goes before the stations under the frequencies are asked for again,
/// nautical miles.
const NAMES_NM: f64 = 1.0;
/// The points besides airports that have a frequency, and how their kind is written.
const SITES: [(PointKind, &str); 3] = [
    (PointKind::Vor, "VOR"),
    (PointKind::Centre, "ARTCC"),
    (PointKind::FlightService, "FSS"),
];

/// Where the navigator is, and which way it goes over the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Here {
    pub(crate) at: LatLon,
    pub(crate) track_deg: Option<f64>,
}

impl Here {
    pub(crate) fn of(unit: &Navigator) -> Option<Self> {
        let report = unit.position()?;
        Some(Self {
            at: LatLon::new(report.latitude.get(), report.longitude.get()),
            track_deg: report.track.map(Direction::get),
        })
    }

    fn has_kept_its_track(self, since: Self) -> bool {
        match (self.track_deg, since.track_deg) {
            (Some(now), Some(then)) => wrap_180(now - then).abs() < LIST_DEG,
            (now, then) => now == then,
        }
    }
}

/// An answer, with where the aircraft was then and which points the plan had.
#[derive(Debug, Clone, PartialEq)]
struct List {
    here: Here,
    plan: Vec<Ident>,
    answer: Answer,
}

/// What the databases last told, so that they are not asked at every step.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stations {
    list: Option<List>,
    names: Option<(LatLon, [Frequency; 4], [Option<Found>; 4])>,
    /// The waypoints that were looked for, round which place, without the way to them.
    places: Option<(LatLon, Places)>,
    /// The list for an airway that was asked for last.
    airways: Option<(AirwayList, Vec<AirwayRow>)>,
    /// The way of which a picture was asked for last, if it was not that of the plan.
    pub(crate) way: Option<Looked>,
    /// The map of the last picture.
    pub(crate) map: KeptMap,
    /// The waypoint that was asked about last, and what is known of it, without the way to it.
    facts: Option<(Waypoint, Facts)>,
    /// The waypoints of the crew as they were when they were last looked at, and what was told of
    /// them, without the way to each.
    own: Vec<NavPoint>,
    /// The points of the plan or the recent ones, as they were when a list was last made of them.
    aboard: Vec<NavPoint>,
    user: Option<UserAnswer>,
    /// The safe heights.
    heights: Option<Heights>,
    /// That along the stretch of a trip.
    trip: Option<Along>,
    /// Those along the legs in the list of the plan.
    cleared: [Option<Cleared>; LegsAsked::COUNT],
    /// The procedures of the airport that was asked about last.
    procedures: Option<procedures::Airport>,
    /// The airspaces, those of which the crew has to know, and the one that was asked about.
    around: Option<airspaces::Around>,
    look: Option<airspaces::Look>,
    airspace: Option<airspaces::Asked>,
    /// What lies on its map.
    on_map: map::OnMap,
}

impl Stations {
    /// The answer to what `unit` wants to know, whose plan is `plan`, and the stations under its
    /// frequencies.
    pub(crate) fn answer(
        &mut self,
        unit: &Navigator,
        plan: &FlightPlan,
        db: &dyn NavDb,
    ) -> (Option<Answer>, [Option<Found>; 4]) {
        let Some(here) = Here::of(unit) else {
            (self.list, self.names) = (None, None);
            return (None, [None; 4]);
        };
        (
            self.listed(unit.query(), here, plan, db),
            self.named(unit, here, db),
        )
    }

    fn listed(
        &mut self,
        query: Option<Query>,
        here: Here,
        plan: &FlightPlan,
        db: &dyn NavDb,
    ) -> Option<Answer> {
        let query = query?;
        let points = || plan.points().map(|point| point.ident);
        let still_holds = |list: &List| {
            list.answer.query == query
                && list.here.at.distance_nm(here.at) < LIST_NM
                && here.has_kept_its_track(list.here)
                && points().eq(list.plan.iter().copied())
        };
        if !self.list.as_ref().is_some_and(still_holds) {
            self.list = Some(List {
                here,
                plan: points().collect(),
                answer: list(query, here, plan, db),
            });
        }
        self.list.as_ref().map(|list| list.answer)
    }

    fn named(&mut self, unit: &Navigator, here: Here, db: &dyn NavDb) -> [Option<Found>; 4] {
        let Some(asked) = unit.looks_up() else {
            return [None; 4];
        };
        if let Some((since, of, names)) = self.names
            && of == asked
            && since.distance_nm(here.at) < NAMES_NM
        {
            return names;
        }
        let names = names(asked, here.at, db);
        self.names = Some((here.at, asked, names));
        names
    }
}

/// The frequency `khz` of the radio on `side`.
fn frequency(side: Side, khz: u32) -> Option<Frequency> {
    match side {
        Side::Com => ComChannel::new(khz).ok().map(Frequency::Com),
        Side::Nav => NavChannel::new(khz).ok().map(Frequency::Nav),
    }
}

fn list(query: Query, here: Here, plan: &FlightPlan, db: &dyn NavDb) -> Answer {
    let mut entries = [None; ENTRIES];
    let mut put = |found: &mut dyn Iterator<Item = Entry>| {
        for (place, entry) in entries.iter_mut().zip(found) {
            *place = Some(entry);
        }
    };
    let place =
        |at: LatLon, ident: &str, name: &str, offer: Offer| entry(here, (at, ident, name), offer);
    match query {
        Query::Nearest(filter @ (Filter::ComAirports | Filter::NavAirports)) => {
            let around = db.nearest(PointKind::Airport, here.at, AIRPORTS);
            let mut found = around.iter().filter_map(|point| {
                let airport = db.airport(&point.ident)?;
                let offer = offer(&airport, filter.side())?;
                place(point.at, &point.ident, &point.name, offer)
            });
            put(&mut found);
        }
        Query::Nearest(filter @ (Filter::FlightServices | Filter::Centres | Filter::Ranges)) => {
            let around = db.nearest(site(filter), here.at, ENTRIES);
            let mut found = around.iter().filter_map(|point| {
                let offer = Offer::One(frequency(filter.side(), point.khz?)?, None);
                place(point.at, &point.ident, &point.name, offer)
            });
            put(&mut found);
        }
        Query::Plan(side) => {
            let around = stations_of(plan);
            let mut found = around.iter().filter_map(|point| {
                let offer = match point.kind {
                    PointKind::Airport => offer(&db.airport(&point.ident)?, side)?,
                    _ => Offer::One(frequency(side, point.khz?)?, None),
                };
                place(point.at, &point.ident, &point.name, offer)
            });
            put(&mut found);
        }
        Query::Station(side, station) => {
            if let Some(airport) = db.airport(station.as_str()) {
                let at = airport.point.at;
                let mut found = airport.frequencies.iter().filter_map(|given| {
                    let offer = Offer::One(frequency(side, given.khz)?, notes(&given.notes));
                    place(at, station.as_str(), &given.service, offer)
                });
                put(&mut found);
            }
        }
    }
    Answer { query, entries }
}

/// The points of `plan`, one to which it comes back only once.
fn stations_of(plan: &FlightPlan) -> Vec<&NavPoint> {
    let mut stations: Vec<&NavPoint> = Vec::new();
    for point in plan.points() {
        let is_it = |known: &&NavPoint| known.ident == point.ident && known.kind == point.kind;
        if !stations.iter().any(is_it) {
            stations.push(point);
        }
    }
    stations
}

/// The kind of point that `filter` leaves in a list, for those that are no airports.
const fn site(filter: Filter) -> PointKind {
    match filter {
        Filter::ComAirports | Filter::NavAirports => PointKind::Airport,
        Filter::FlightServices => PointKind::FlightService,
        Filter::Centres => PointKind::Centre,
        Filter::Ranges => PointKind::Vor,
    }
}

/// What `airport` offers the radio on `side`.
fn offer(airport: &Airport, side: Side) -> Option<Offer> {
    let usable =
        |given: &AirportFrequency| frequency(side, given.khz).map(|found| (found, given.clone()));
    let mut offered = airport.frequencies.iter().filter_map(usable);
    let (first, given) = offered.next()?;
    Some(match offered.next() {
        Some(_) => Offer::Several,
        None => Offer::One(first, notes(&given.notes)),
    })
}

fn entry(here: Here, (at, ident, name): (LatLon, &str, &str), offer: Offer) -> Option<Entry> {
    let course_deg = here.at.course_deg(at);
    let direction = |deg| Direction::new(wrap_360(deg)).ok();
    Some(Entry {
        station: StationIdent::new(ident).ok()?,
        name: cut(name),
        distance: Miles::new(here.at.distance_nm(at)).ok()?,
        bearing: direction(course_deg)?,
        ahead: here
            .track_deg
            .and_then(|track_deg| direction(course_deg - track_deg)),
        offer,
    })
}

/// The nearest station under each of `asked`.
fn names(asked: [Frequency; 4], here: LatLon, db: &dyn NavDb) -> [Option<Found>; 4] {
    let mut nearest = Nearest {
        asked,
        places: [None; 4],
    };
    for point in db.nearest(PointKind::Airport, here, AROUND) {
        if let Some(airport) = db.airport(&point.ident) {
            let away_nm = here.distance_nm(point.at);
            for given in &airport.frequencies {
                nearest.hear(given.khz, away_nm, &point.ident, &given.service);
            }
        }
    }
    for (kind, written) in SITES {
        for point in db.nearest(kind, here, AROUND) {
            if let Some(khz) = point.khz {
                nearest.hear(khz, here.distance_nm(point.at), &point.ident, written);
            }
        }
    }
    nearest.places.map(|place| place.map(|(_, found)| found))
}

/// The nearest station found so far under each frequency, with its distance.
struct Nearest {
    asked: [Frequency; 4],
    places: [Option<(f64, Found)>; 4],
}

impl Nearest {
    /// Takes in that `ident` has `service` on `khz`.
    fn hear(&mut self, khz: u32, away_nm: f64, ident: &str, service: &str) {
        for (frequency, place) in self.asked.iter().zip(&mut self.places) {
            if frequency.khz() != khz {
                continue;
            }
            let Ok(station) = StationIdent::new(ident) else {
                continue;
            };
            let found = Found {
                frequency: *frequency,
                station,
                kind: kind(service),
                has_others: place.is_some(),
            };
            match place {
                Some((nearest_nm, nearest)) if *nearest_nm <= away_nm => nearest.has_others = true,
                _ => *place = Some((away_nm, found)),
            }
        }
    }
}
