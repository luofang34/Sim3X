//! What the databases tell the second radio: the lists of its search, and the station it is on.

use alloc::vec::Vec;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{Database, NavDb, NavPoint, PointKind};
use sim3x_lines::{ComChannel, Miles, NavChannel, StationIdent};
use sim3x_navigator::Navigator;
use sim3x_second_radio::{
    Answer, Band, ENTRIES, Entry, Frequency, KnownStation, Nearest, Offer, Query, REACH_NM,
    SecondRadio, Text, Way, is_range,
};

use super::{AIRPORTS, AROUND, Here, LIST_NM, NAMES_NM, cut, entry, kind};
use crate::fitting::ToSecondRadio;

/// How many of the nearest airports are looked at for what few of them have.
const FEW_HAVE: usize = 2 * AIRPORTS;

/// What the databases last told the second radio, so that they are not asked at every step.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SecondStations {
    list: Option<(Option<LatLon>, Answer)>,
    /// The station on a channel, by what was around the aircraft at a place.
    known: Option<(LatLon, NavChannel, Option<Site>)>,
}

/// A station and where it stands.
type Site = (Option<StationIdent>, LatLon);

impl SecondStations {
    /// What `unit` learns of the databases, and of its position by the `navigator` if it has a
    /// line to that one.
    pub fn answer(
        &mut self,
        unit: &SecondRadio,
        navigator: Option<&Navigator>,
        db: &dyn NavDb,
    ) -> ToSecondRadio {
        let here = navigator
            .filter(|_| unit.hears_position())
            .and_then(Here::of);
        let lacks_database = db.missing().contains(&Database::Navigation);
        let reaches = here.filter(|_| !lacks_database);
        ToSecondRadio {
            has_position: here.is_some(),
            lacks_database,
            answer: self.listed(unit.query(), here, db),
            known: reaches.and_then(|here| self.known(unit, here.at, db)),
        }
    }

    fn listed(
        &mut self,
        query: Option<Query>,
        here: Option<Here>,
        db: &dyn NavDb,
    ) -> Option<Answer> {
        let query = query?;
        let still_holds = |(since, answer): &(Option<LatLon>, Answer)| {
            let has_stayed = match (query, since, here) {
                // The frequencies of a station are the same from everywhere.
                (Query::Station(..), ..) => true,
                (_, Some(since), Some(here)) => since.distance_nm(here.at) < LIST_NM,
                _ => false,
            };
            answer.query == query && has_stayed
        };
        if !self.list.as_ref().is_some_and(still_holds) {
            let at = here.map(|here| here.at);
            self.list = Some((
                at,
                Answer {
                    query,
                    entries: entries(query, here, db),
                },
            ));
        }
        self.list.map(|(_, answer)| answer)
    }

    /// The station that `unit` is tuned to by where it is.
    fn known(&mut self, unit: &SecondRadio, here: LatLon, db: &dyn NavDb) -> Option<KnownStation> {
        let active = unit.memory().nav.channels.active;
        let holds = |(since, channel, _): &(LatLon, NavChannel, _)| {
            *channel == active && since.distance_nm(here) < NAMES_NM
        };
        if !self.known.as_ref().is_some_and(holds) {
            self.known = Some((here, active, on(active, here, db)));
        }
        let (_, channel, station) = self.known?;
        let (ident, at) = station?;
        Some(KnownStation {
            channel,
            ident,
            distance: Miles::new(here.distance_nm(at)).ok(),
        })
    }
}

/// What stands in the list that `query` asks for.
fn entries(query: Query, here: Option<Here>, db: &dyn NavDb) -> [Option<Entry>; ENTRIES] {
    let mut entries = [None; ENTRIES];
    let mut put = |found: &mut dyn Iterator<Item = Entry>| {
        for (place, entry) in entries.iter_mut().zip(found) {
            *place = Some(entry);
        }
    };
    match (query, here) {
        (Query::Station(band, station), _) => {
            let airport = db.airport(station.as_str());
            let given = airport.iter().flat_map(|airport| &airport.frequencies);
            put(&mut given.filter_map(|given| {
                Some(Entry {
                    station,
                    name: text(&given.service),
                    service: text(kind(&given.service).as_str()),
                    way: None,
                    offer: Offer::One(frequency(band, given.khz)?),
                })
            }));
        }
        (Query::Nearest(what), Some(here)) => around(what, here, db, &mut put),
        (Query::Nearest(_), None) => {}
    }
    entries
}

/// Puts what is around the aircraft, the nearest first.
fn around(
    what: Nearest,
    here: Here,
    db: &dyn NavDb,
    put: &mut dyn FnMut(&mut dyn Iterator<Item = Entry>),
) {
    let variation_deg = db.variation_deg(here.at);
    let points = |kind, limit| {
        let mut points = db.nearest(kind, here.at, limit);
        points.retain(|point| here.at.distance_nm(point.at) <= REACH_NM);
        points
    };
    let place = |point: &NavPoint, service: &str, offer| {
        let offered = super::Offer::Several;
        let given = (point.at, &*point.ident, &*point.name);
        let found = entry(here, variation_deg, given, offered)?;
        Some(Entry {
            station: found.station,
            name: text(found.name.as_str()),
            service: text(kind(service).as_str()),
            way: Some(Way {
                distance: found.distance,
                bearing: found.bearing,
            }),
            offer,
        })
    };
    let airports = |limit| {
        let points = points(PointKind::Airport, limit).into_iter();
        points.filter_map(|point| Some((db.airport(&point.ident)?, point)))
    };
    let sites = |kind, band, service: &'static str| {
        let points = points(kind, ENTRIES).into_iter();
        points.filter_map(move |point| {
            place(&point, service, Offer::One(frequency(band, point.khz?)?))
        })
    };
    match what {
        Nearest::Airports => put(&mut airports(AIRPORTS).filter_map(|(airport, point)| {
            let mut given = airport.frequencies.iter();
            let mut usable = given.by_ref().filter_map(|given| {
                Some((frequency(Band::Com, given.khz)?, given.service.as_str()))
            });
            let (first, service) = usable.next()?;
            let offer = match usable.next() {
                Some(_) => Offer::Several,
                None => Offer::One(first),
            };
            place(&point, service, offer)
        })),
        Nearest::Weather => put(&mut airports(FEW_HAVE).filter_map(|(airport, point)| {
            let mut broadcasts = airport
                .frequencies
                .iter()
                .filter(|given| given.is_automatic());
            broadcasts.find_map(|given| {
                let offer = Offer::One(frequency(Band::Com, given.khz)?);
                place(&point, &given.service, offer)
            })
        })),
        // An airport with several of them stands there once for each.
        Nearest::Localizers => put(&mut airports(FEW_HAVE).flat_map(|(airport, point)| {
            let aids = airport.frequencies.into_iter().filter_map(move |given| {
                let channel = localizer(given.khz)?;
                let offer = Offer::One(Frequency::Nav(channel));
                let entry = place(&point, &given.service, offer)?;
                Some(Entry {
                    name: text(&given.service),
                    ..entry
                })
            });
            aids.collect::<Vec<_>>()
        })),
        Nearest::Centres => put(&mut sites(PointKind::Centre, Band::Com, "ARTCC")),
        Nearest::FlightServices => put(&mut sites(PointKind::FlightService, Band::Com, "FSS")),
        Nearest::Ranges => put(&mut sites(PointKind::Vor, Band::Nav, "VOR")),
    }
}

/// The nearest station on `channel`.
fn on(channel: NavChannel, here: LatLon, db: &dyn NavDb) -> Option<Site> {
    let known = |point: &NavPoint| (StationIdent::new(&point.ident).ok(), point.at);
    let is_near = |point: &NavPoint| here.distance_nm(point.at) <= REACH_NM;
    if is_range(channel) {
        let ranges = db.nearest(PointKind::Vor, here, AROUND);
        let mut near = ranges.iter().filter(|point| is_near(point));
        return near
            .find(|point| point.khz == Some(channel.khz()))
            .map(known);
    }
    let airports = db.nearest(PointKind::Airport, here, AROUND);
    let mut near = airports.iter().filter(|point| is_near(point));
    near.find(|point| {
        let airport = db.airport(&point.ident);
        airport.is_some_and(|airport| {
            let mut given = airport.frequencies.iter();
            given.any(|given| localizer(given.khz) == Some(channel))
        })
    })
    .map(known)
}

/// The channel of the localizer on `khz`, if there can be one.
fn localizer(khz: u32) -> Option<NavChannel> {
    NavChannel::new(khz)
        .ok()
        .filter(|channel| !is_range(*channel))
}

/// The frequency `khz` of the radio for `band`.
fn frequency(band: Band, khz: u32) -> Option<Frequency> {
    match band {
        Band::Com => ComChannel::new(khz).ok().map(Frequency::Com),
        Band::Nav => NavChannel::new(khz).ok().map(Frequency::Nav),
    }
}

/// As much of `text` as the unit has room for.
fn text<const N: usize>(text: &str) -> Text<N> {
    Text::new(cut::<N>(text).as_str()).unwrap_or(Text::EMPTY)
}
