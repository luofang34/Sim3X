//! The pages with what is known of a waypoint (sec. 7).

mod facts;
mod work;

use crate::navigator::Navigator;
use crate::nearest::AirspaceSector;
use crate::pages::Page;
use crate::plan::{Waypoint, WaypointKind};
use crate::scroll::Scroll;

pub use facts::{
    AirportFacts, AirportWeather, Facts, Lights, NOTAMS, RUNWAYS, Reference, RunwayFacts, SERVICES,
    Service, Traffic, UserFacts, VRPS, VrpEntry,
};

/// A page with what is known of a waypoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum InfoPage {
    /// The kinds of waypoints.
    Menu,
    /// The page of a waypoint of that kind, once one was chosen.
    Point(WaypointKind, Option<Waypoint>),
    /// More of an airport.
    Airport(Waypoint),
    /// One of its runways, by its place.
    Runway(Waypoint, usize),
    /// The list to choose another from. It stands on the page with the runway.
    Runways(Waypoint, usize, Scroll),
    /// The frequencies of an airport or of whoever controls an airspace.
    Services(Subject, Scroll),
    /// All that is known of one of them, by its place.
    Service(Subject, usize),
    /// The visual reporting points near an airport (sec. 7.2.9).
    Vrps(Waypoint, Scroll),
    /// Weather reports (METAR / TAF) for an airport.
    Weather(Waypoint),
    /// Notices (NOTAMs) for an airport.
    Notices(Waypoint, Scroll),
    /// The page of an airspace (sec. 12.8).
    Airspace(AirspaceSector),
}

/// Whose frequencies are listed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Subject {
    /// An airport.
    Airport(Waypoint),
    /// Whoever controls an airspace.
    Airspace(AirspaceSector),
}

impl InfoPage {
    /// The waypoint it is about.
    pub(crate) const fn waypoint(self) -> Option<Waypoint> {
        match self {
            Self::Menu
            | Self::Airspace(_)
            | Self::Services(Subject::Airspace(_), _)
            | Self::Service(Subject::Airspace(_), _) => None,
            Self::Point(_, chosen) => chosen,
            Self::Airport(waypoint)
            | Self::Runway(waypoint, _)
            | Self::Runways(waypoint, ..)
            | Self::Services(Subject::Airport(waypoint), _)
            | Self::Service(Subject::Airport(waypoint), _)
            | Self::Vrps(waypoint, _)
            | Self::Weather(waypoint)
            | Self::Notices(waypoint, _) => Some(waypoint),
        }
    }

    /// The scroll state of a list page.
    pub(crate) const fn scroll_mut(&mut self) -> Option<&mut Scroll> {
        match self {
            Self::Runways(.., scroll)
            | Self::Services(_, scroll)
            | Self::Vrps(_, scroll)
            | Self::Notices(_, scroll) => Some(scroll),
            _ => None,
        }
    }

    /// The airspace it is about.
    pub(crate) const fn airspace(self) -> Option<AirspaceSector> {
        match self {
            Self::Airspace(sector)
            | Self::Services(Subject::Airspace(sector), _)
            | Self::Service(Subject::Airspace(sector), _) => Some(sector),
            _ => None,
        }
    }
}

/// A key of the page with the kinds of waypoints (fig. 7-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InfoKey {
    /// Waypoints of a kind that the databases have.
    Kind(WaypointKind),
    /// Those of the crew.
    User,
    /// Makes one more of those.
    Create,
    /// Takes some from a card.
    Import,
}

impl InfoKey {
    /// Every key, row by row.
    pub const ALL: [Self; 8] = [
        Self::Kind(WaypointKind::Airport),
        Self::Kind(WaypointKind::Intersection),
        Self::Kind(WaypointKind::Vor),
        Self::Kind(WaypointKind::Visual),
        Self::Kind(WaypointKind::Ndb),
        Self::User,
        Self::Create,
        Self::Import,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kind(WaypointKind::Airport) => "Airport",
            Self::Kind(kind) => kind.as_str(),
            Self::User => "User WPT",
            Self::Create => "Create WPT",
            Self::Import => "Import WPTs",
        }
    }
}

/// A key of the page of an airport (fig. 7-4). Helipads are omitted (no navdata record type);
/// exact placement of `Vrps` in the four-by-two grid is assumed because fig. 7-4 shows seven keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AirportKey {
    /// More of it.
    Info,
    /// Its procedures.
    Procedures,
    /// Its runways.
    Runways,
    /// Visual reporting points near it (sec. 7.2.9).
    Vrps,
    /// It on a map.
    Preview,
    /// Its frequencies.
    Services,
    /// Its weather.
    Weather,
    /// The notices to those who fly there.
    Notices,
}

impl AirportKey {
    /// Every key, row by row.
    pub const ALL: [Self; 8] = [
        Self::Info,
        Self::Procedures,
        Self::Runways,
        Self::Vrps,
        Self::Preview,
        Self::Services,
        Self::Weather,
        Self::Notices,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Procedures => "Procedures",
            Self::Runways => "Runways",
            Self::Vrps => "VRPs",
            Self::Preview => "Preview",
            Self::Services => "FREQ",
            Self::Weather => "WX Data",
            Self::Notices => "NOTAMs",
        }
    }
}

/// A touch of a page with what is known of a waypoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoTouch {
    /// A key of the page with the kinds.
    Menu(InfoKey),
    /// The key with the waypoint.
    Waypoint,
    /// 'Preview'.
    Preview,
    /// The key with the frequency of a range.
    Frequency,
    /// 'Frequencies' of an airspace.
    Frequencies,
    /// A key of the page of an airport.
    Airport(AirportKey),
    /// The key with the runway.
    Runway,
    /// A runway in the list, by its place there.
    Choose(usize),
    /// The key with the frequency for the lights of a runway.
    Lights,
    /// The frequency in a row, by its place in view.
    Service(usize),
    /// 'More Information' of a row.
    More(usize),
    /// The frequency on the page with all that is known of it.
    Detailed,
    /// A visual reporting point in the nearest-VRP list, by its row in view.
    Vrp(usize),
}

impl Navigator {
    /// The waypoint of which the page that is shown tells everything.
    pub fn asks_about(&self) -> Option<Waypoint> {
        match self.session.pages.shown {
            Page::Info(page) if self.is_started() => page.waypoint(),
            _ => None,
        }
    }

    /// What is known of it. One of the crew is known by its name, since the crew can move it at
    /// another display.
    pub(crate) fn facts(&self) -> Option<&Facts> {
        let asked = self.asks_about()?;
        let named = |waypoint: &Waypoint| (waypoint.kind, waypoint.ident);
        let facts = self.inputs.facts();
        facts.filter(|facts| {
            let told = &facts.place.waypoint;
            *told == asked || (told.kind == WaypointKind::User && named(told) == named(&asked))
        })
    }

    /// The same, if it is an airport.
    pub(crate) fn airport_facts(&self) -> Option<&AirportFacts> {
        self.facts()?.airport.as_ref()
    }
}
