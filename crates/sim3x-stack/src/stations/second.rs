//! What the databases tell the second radio: the lists of its search, and the station it is on.

use alloc::vec::Vec;

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::{Database, Holds, NavDb, NavPoint, PointKind};
use sim3x_lines::{ComChannel, Direction, Miles, NavChannel};
use sim3x_navigator::{Found, Navigator};
use sim3x_second_radio::{
    Answer, Band, ENTRIES, Edition, Entry, Frequency, KnownStation, LABEL, Labels, LookUp, Named,
    Nearest, Offer, Query, REACH_NM, SecondRadio, Text, Way, is_range, label,
};

use super::{AIRPORTS, AROUND, Here, LIST_NM, NAMES_NM, cut, entry, kind};
use crate::fitting::ToSecondRadio;

/// How many of the nearest airports are looked at for what few of them have.
const FEW_HAVE: usize = 2 * AIRPORTS;

/// What the databases last told the second radio, so that they are not asked at every step.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SecondStations {
    list: Option<(Option<LatLon>, Answer)>,
    /// The names of the stations on its channels, by what was around the aircraft at a place.
    labels: Option<(LatLon, LookUp, Labels)>,
    /// Where the range on its active channel stands, likewise.
    known: Option<(LatLon, NavChannel, Option<LatLon>)>,
    edition: Option<Option<Edition>>,
}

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
            edition: self.edition(unit, db),
            labels: reaches.map_or_else(Labels::default, |here| self.labels(unit, here.at, db)),
            known: reaches.and_then(|here| self.known(unit, here.at, db)),
        }
    }

    /// The database that the lists come from, asked for once each time that its page opens.
    fn edition(&mut self, unit: &SecondRadio, db: &dyn NavDb) -> Option<Edition> {
        if !unit.wants_edition() {
            self.edition = None;
            return None;
        }
        *self.edition.get_or_insert_with(|| {
            let editions = db.editions();
            let mut holding = editions.iter().filter(|one| one.holds == Holds::Navigation);
            holding.next().map(|edition| Edition {
                cycle: text(&edition.cycle),
                region: text(&edition.coverage),
                effective: text(&edition.effective),
                expires: text(&edition.expires),
            })
        })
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

    /// What is under the frequencies of `unit`, by what the navigator is told of its own.
    fn labels(&mut self, unit: &SecondRadio, here: LatLon, db: &dyn NavDb) -> Labels {
        let Some(asked) = unit.looks_up() else {
            return Labels::default();
        };
        let holds = |(since, of, _): &(LatLon, LookUp, _)| {
            *of == asked && since.distance_nm(here) < NAMES_NM
        };
        if !self.labels.as_ref().is_some_and(holds) {
            self.labels = Some((here, asked, labels(asked, here, db)));
        }
        self.labels
            .map_or_else(Labels::default, |(.., labels)| labels)
    }

    /// The range that `unit` is tuned to by where it is.
    fn known(&mut self, unit: &SecondRadio, here: LatLon, db: &dyn NavDb) -> Option<KnownStation> {
        let active = unit.memory().nav.channels.active;
        let holds = |(since, channel, _): &(LatLon, NavChannel, _)| {
            *channel == active && since.distance_nm(here) < NAMES_NM
        };
        if !self.known.as_ref().is_some_and(holds) {
            self.known = Some((here, active, range(active, here, db)));
        }
        let (_, channel, at) = self.known?;
        Some(KnownStation {
            channel,
            distance: Miles::new(here.distance_nm(at?)).ok()?,
        })
    }
}

/// The names of the stations on the channels of `asked`.
fn labels(asked: LookUp, here: LatLon, db: &dyn NavDb) -> Labels {
    use sim3x_navigator::Frequency::{Com, Nav};
    let (com, nav) = (asked.com, asked.nav);
    let of = [
        Com(com.active),
        Com(com.standby),
        Nav(nav.active),
        Nav(nav.standby),
    ];
    let label = |found: Found| label(found.station, text(found.kind.as_str()), found.has_others);
    let [active, standby, nav_active, nav_standby] =
        super::names(of, here, db).map(|found| found.map(label));
    Labels {
        com: [named(com.active, active), named(com.standby, standby)],
        nav: [
            named(nav.active, nav_active),
            named(nav.standby, nav_standby),
        ],
    }
}

fn named<T>(channel: T, label: Option<Text<LABEL>>) -> Option<Named<T>> {
    label.map(|label| Named { channel, label })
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
        let found = entry(here, given, offered)?;
        Some(Entry {
            station: found.station,
            name: text(found.name.as_str()),
            service: text(kind(service).as_str()),
            way: Some(Way {
                distance: found.distance,
                // This unit gives it from the magnetic north.
                bearing: Direction::new(wrap_360(found.bearing.get() - variation_deg)).ok()?,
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

/// Where the nearest range on `channel` stands. A localizer has no distance on the screen.
fn range(channel: NavChannel, here: LatLon, db: &dyn NavDb) -> Option<LatLon> {
    let ranges = db.nearest(PointKind::Vor, here, AROUND);
    let mut near = ranges
        .iter()
        .filter(|point| point.khz == Some(channel.khz()) && here.distance_nm(point.at) <= REACH_NM);
    near.next().map(|point| point.at)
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
