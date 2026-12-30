//! What the unit asks its databases about frequencies, and what they answer.

use sim3x_lines::{Direction, Miles, StationIdent};

use crate::frequency::{Frequency, Side};
use crate::navigator::Navigator;
use crate::nearest::{NearestPage, STATIONS};
use crate::pages::Page;
use crate::plan::NEAREST_NM;
use crate::text::Text;

/// How many entries an answer has at most.
pub const ENTRIES: usize = 20;

/// Which stations a list of the nearest has (NTN-030, NTN-031).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Filter {
    /// Airports with frequencies for speech.
    ComAirports,
    /// Flight service stations.
    FlightServices,
    /// Control centres.
    Centres,
    /// Airports with frequencies for navigation.
    NavAirports,
    /// Omnidirectional ranges.
    Ranges,
}

impl Filter {
    /// Those for `side`, the first of them first chosen.
    pub const fn all(side: Side) -> &'static [Self] {
        match side {
            Side::Com => &[Self::ComAirports, Self::FlightServices, Self::Centres],
            Side::Nav => &[Self::NavAirports, Self::Ranges],
        }
    }

    /// The radio it is for.
    pub const fn side(self) -> Side {
        match self {
            Self::ComAirports | Self::FlightServices | Self::Centres => Side::Com,
            Self::NavAirports | Self::Ranges => Side::Nav,
        }
    }

    pub(crate) const fn first(side: Side) -> Self {
        match side {
            Side::Com => Self::ComAirports,
            Side::Nav => Self::NavAirports,
        }
    }

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ComAirports | Self::NavAirports => "Airport",
            Self::FlightServices => "FSS",
            Self::Centres => "ARTCC",
            Self::Ranges => "VOR",
        }
    }
}

/// What the unit wants to know for the page that is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Query {
    /// The nearest stations, the nearest first.
    Nearest(Filter),
    /// The stations of the flight plan for one of the radios, in its order.
    Plan(Side),
    /// Every frequency of a station for one of the radios.
    Station(Side, StationIdent),
}

/// The answer to a [`Query`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Answer {
    /// What was asked. An answer to anything else than what the page needs is not shown.
    pub query: Query,
    /// The entries.
    pub entries: [Option<Entry>; ENTRIES],
}

/// An entry in a list of stations or of their frequencies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    /// The station.
    pub station: StationIdent,
    /// Its name, or in the list of one station what the frequency is for.
    pub name: Text<24>,
    /// How far away it is.
    pub distance: Miles,
    /// The true bearing to it.
    pub bearing: Direction,
    /// Where it lies, clockwise from the direction of flight, if that is known.
    pub ahead: Option<Direction>,
    /// What can be tuned there.
    pub offer: Offer,
}

/// What an entry offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// One frequency, and what else is known of it.
    One(Frequency, Option<Text<48>>),
    /// Several, which are in a list of their own.
    Several,
}

/// The nearest station with a frequency that is tuned, from the position and the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// The frequency.
    pub frequency: Frequency,
    /// The station.
    pub station: StationIdent,
    /// Its kind.
    pub kind: Text<8>,
    /// Other stations or services have the same frequency.
    pub has_others: bool,
}

impl Navigator {
    /// What the page that is shown wants to know. Nothing without a position (NTN-035).
    pub fn query(&self) -> Option<Query> {
        let query = match self.session.pages.shown {
            Page::NearestFrequencies(filter, _)
            | Page::Nearest(NearestPage::Stations(filter, _)) => Query::Nearest(filter),
            Page::PlanFrequencies(side, _) => Query::Plan(side),
            Page::Station(side, station, _) | Page::Details(side, station, _) => {
                Query::Station(side, station)
            }
            _ => return None,
        };
        (self.is_started() && self.session.fix.is_usable()).then_some(query)
    }

    /// The entries for the page that is shown.
    pub(crate) fn entries(&self) -> [Option<Entry>; ENTRIES] {
        let answer = self.inputs.stations();
        let fitting = answer.filter(|answer| self.query() == Some(answer.query));
        let entries = fitting.map_or([None; ENTRIES], |answer| answer.entries);
        if !matches!(self.session.pages.shown, Page::Nearest(_)) {
            return entries;
        }
        let near = |entry: &Entry| entry.distance.get() <= NEAREST_NM;
        let mut nearest = entries.into_iter().flatten().filter(near).take(STATIONS);
        core::array::from_fn(|_| nearest.next())
    }

    /// The frequencies for which the unit wants to know the nearest station: the active and
    /// the standby one of both radios. None while the look-up is off or there is no position
    /// (NTN-041, NTN-044).
    pub fn looks_up(&self) -> Option<[Frequency; 4]> {
        let radios = &self.memory.radios;
        let has_position = self.is_on() && self.session.fix.is_usable();
        (self.memory.settings.names_stations && has_position).then(|| {
            let [com, nav] = [Side::Com, Side::Nav].map(|side| radios.channels(side));
            [com.active, com.standby, nav.active, nav.standby]
        })
    }

    /// The station under `frequency`. It is always the nearest that the databases tell now
    /// (NTN-043).
    pub(crate) fn found(&self, frequency: Frequency) -> Option<Found> {
        self.looks_up()?;
        let mut found = self.inputs.found.iter().flatten();
        found.find(|found| found.frequency == frequency).copied()
    }
}
