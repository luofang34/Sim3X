//! The pages with what is nearest to the aircraft (sec. 12).

mod airspace;

use sim3x_lines::Refused;

use crate::frequency::Frequency;
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::plan::{Place, Places, Search, WaypointKind};
use crate::scroll::Scroll;
use crate::stations::{Filter, Offer};
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

pub use airspace::{
    AIRSPACE_SERVICES, AIRSPACES, AirspaceFacts, AirspaceSector, AirspaceStatus, Airspaces,
    NearAirspace,
};

/// How many centres and flight service stations are told (sec. 12.9 and 12.10).
pub(crate) const STATIONS: usize = 5;

/// A page with what is nearest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum NearestPage {
    /// What can be asked for.
    Menu(Scroll),
    /// Waypoints.
    Waypoints(NearestList, Scroll),
    /// Stations that are called on a frequency.
    Stations(Filter, Scroll),
    /// Airspaces.
    Airspaces(Scroll),
}

/// The waypoints of a list of the nearest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NearestList {
    /// All of a kind.
    Kind(WaypointKind),
    /// Airports with a frequency on which their weather is read out (sec. 12.11).
    Weather,
    /// Heliports nearest to the aircraft.
    Heliports,
}

/// A key of the page that leads to these lists (fig. 12-1). Those that come after the first
/// eight are named in fig. 12-2; their order is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NearestKey {
    /// A list of waypoints.
    Waypoints(NearestList),
    /// The waypoints of the crew.
    User,
    /// Airspaces.
    Airspace,
    /// Centres or flight service stations.
    Stations(Filter),
}

impl NearestKey {
    /// Every key, row by row.
    pub const ALL: [Self; 11] = [
        Self::Waypoints(NearestList::Kind(WaypointKind::Airport)),
        Self::Waypoints(NearestList::Kind(WaypointKind::Intersection)),
        Self::Waypoints(NearestList::Kind(WaypointKind::Vor)),
        Self::Waypoints(NearestList::Kind(WaypointKind::Visual)),
        Self::Waypoints(NearestList::Kind(WaypointKind::Ndb)),
        Self::User,
        Self::Airspace,
        Self::Stations(Filter::Centres),
        Self::Stations(Filter::FlightServices),
        Self::Waypoints(NearestList::Weather),
        Self::Waypoints(NearestList::Heliports),
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Waypoints(NearestList::Kind(WaypointKind::Airport)) => "Airport",
            Self::Waypoints(NearestList::Kind(kind)) => kind.as_str(),
            Self::Waypoints(NearestList::Heliports) => "Heliport",
            Self::Waypoints(NearestList::Weather) => "WX FREQ",
            Self::User => "User WPT",
            Self::Airspace => "Airspace",
            Self::Stations(filter) => filter.as_str(),
        }
    }
}

/// What a list of the nearest tells of a waypoint besides the way to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Listed {
    /// Nothing.
    Nothing,
    /// The best approach to an airport, and how long its longest runway is, feet (fig. 12-3).
    Landing {
        /// The approach, in the words of the databases.
        approach: Text<8>,
        /// The runway.
        runway_ft: Option<f64>,
    },
    /// The frequency of a beacon, kilohertz. No radio here receives it (fig. 12-13).
    Beacon(u32),
    /// A frequency that a radio of the unit can be tuned to, and what is heard there if that is
    /// told (fig. 12-8 and 12-24).
    Sends(Frequency, Text<8>),
}

/// A touch of a page with what is nearest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NearestTouch {
    /// A key of the page that leads to the lists.
    Menu(NearestKey),
    /// The key with the waypoint, by its place in view.
    Waypoint(usize),
    /// The key with the frequency, by its place in view.
    Frequency(usize),
    /// The key with the airspace, by its place in view.
    Airspace(usize),
}

impl Navigator {
    /// Opens the page that leads to the lists.
    pub(crate) fn open_nearest(&mut self) {
        let menu = NearestPage::Menu(Scroll::default());
        self.session.pages.open(Page::Nearest(menu));
    }

    pub(crate) fn touch_nearest(&mut self, touch: NearestTouch) -> Result<(), Refused> {
        let Page::Nearest(page) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        match (page, touch) {
            (NearestPage::Menu(_), NearestTouch::Menu(key)) => self.open_list(key),
            (NearestPage::Waypoints(_, scroll), NearestTouch::Waypoint(line)) => {
                let place = self.place_in_view(scroll, line);
                self.show_info(place.ok_or(Refused::KeyInhibited)?.waypoint)
            }
            (NearestPage::Waypoints(_, scroll), NearestTouch::Frequency(line)) => {
                match self.place_in_view(scroll, line).map(|place| place.listed) {
                    Some(Listed::Sends(frequency, _)) => self.load(Some(frequency)),
                    _ => Err(Refused::KeyInhibited),
                }
            }
            (NearestPage::Airspaces(scroll), NearestTouch::Airspace(line)) => {
                let first = scroll.first(self.airspaces().count(), LINES_IN_VIEW);
                let nth = first.checked_add(line).filter(|_| line < LINES_IN_VIEW);
                self.show_airspace(nth.ok_or(Refused::KeyInhibited)?)
            }
            (NearestPage::Stations(filter, _), NearestTouch::Frequency(line)) => {
                let entry = self.entry_in_view(line).ok_or(Refused::KeyInhibited)?;
                match entry.offer {
                    Offer::One(frequency, _) => self.load(Some(frequency)),
                    Offer::Several => {
                        let scroll = Scroll::default();
                        let page = Page::Station(filter.side(), entry.station, scroll);
                        self.session.pages.open(page);
                        Ok(())
                    }
                }
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn open_list(&mut self, key: NearestKey) -> Result<(), Refused> {
        let scroll = Scroll::default();
        self.session.pages.open(Page::Nearest(match key {
            NearestKey::Waypoints(list) => NearestPage::Waypoints(list, scroll),
            NearestKey::Stations(filter) => NearestPage::Stations(filter, scroll),
            NearestKey::Airspace => NearestPage::Airspaces(scroll),
            NearestKey::User => {
                NearestPage::Waypoints(NearestList::Kind(WaypointKind::User), scroll)
            }
        }));
        Ok(())
    }

    /// What the databases are asked for `list`.
    pub(crate) const fn search_of(&self, list: NearestList) -> Search {
        match list {
            NearestList::Kind(WaypointKind::Airport) => {
                Search::NearestAirports(self.memory.settings.nearest)
            }
            NearestList::Kind(kind) => Search::Nearest(kind),
            NearestList::Heliports => Search::NearestHeliports(self.memory.settings.nearest),
            NearestList::Weather => Search::NearestWeather,
        }
    }

    /// The places that were found, from the first in view on.
    pub(crate) fn places_from(&self, scroll: Scroll) -> impl Iterator<Item = Place> + use<> {
        let places = self.places();
        let first = scroll.first(places.map_or(0, Places::count), LINES_IN_VIEW);
        let found = places.map(|places| places.found);
        found.into_iter().flatten().flatten().skip(first)
    }

    /// The place in the `line`-th row in view.
    pub(crate) fn place_in_view(&self, scroll: Scroll, line: usize) -> Option<Place> {
        self.places_from(scroll).take(LINES_IN_VIEW).nth(line)
    }
}
