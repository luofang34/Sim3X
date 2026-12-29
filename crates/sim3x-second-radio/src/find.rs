//! What the search asks the databases, and what they answer.

use core::fmt;

use sim3x_lines::{ComChannel, Direction, Miles, NavChannel, StationIdent};

use crate::place::Band;
use crate::text::Text;

/// How many entries a list has at most (190-02766-02, "Find a COM Frequency").
pub const ENTRIES: usize = 20;
/// How far away the stations of a list are at most, nautical miles (the same section).
pub const REACH_NM: f64 = 200.0;

/// A frequency of either radio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frequency {
    /// For speech.
    Com(ComChannel),
    /// For navigation.
    Nav(NavChannel),
}

impl fmt::Display for Frequency {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Com(channel) => channel.fmt(to),
            Self::Nav(channel) => channel.fmt(to),
        }
    }
}

/// What the stations of a list around the aircraft are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nearest {
    /// Airports with a frequency for speech.
    Airports,
    /// Centres that control the airspace.
    Centres,
    /// Stations of the flight service.
    FlightServices,
    /// Airports with a broadcast of their weather.
    Weather,
    /// Omnidirectional ranges.
    Ranges,
    /// Localizers.
    Localizers,
}

/// What the unit wants to know of the databases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Query {
    /// What is around the aircraft, the nearest first, no further away than [`REACH_NM`].
    Nearest(Nearest),
    /// The frequencies that the station of this name has for the radio of this band.
    Station(Band, StationIdent),
}

/// What the databases say to a [`Query`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Answer {
    /// What was asked. The unit shows no answer to another question than its own.
    pub query: Query,
    /// What was found, without a gap before the last.
    pub entries: [Option<Entry>; ENTRIES],
}

/// A line of an [`Answer`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    /// The name of the station.
    pub station: StationIdent,
    /// What stands beneath it: the name of the place, or of the service of a frequency.
    pub name: Text<24>,
    /// The service in short, as it is written under a frequency.
    pub service: Text<8>,
    /// The way to it, in a list of what is around the aircraft.
    pub way: Option<Way>,
    /// What it offers.
    pub offer: Offer,
}

/// The way to a station.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    /// How far it is.
    pub distance: Miles,
    /// The magnetic bearing to it.
    pub bearing: Direction,
}

/// What a station offers the radio that searches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// One frequency.
    One(Frequency),
    /// More than one, which [`Query::Station`] asks for.
    Several,
}
