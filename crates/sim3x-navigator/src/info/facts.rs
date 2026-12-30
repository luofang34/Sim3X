//! What the databases tell of a waypoint.

use sim3x_lines::{Direction, Miles};

use crate::frequency::Frequency;
use crate::plan::{Place, Waypoint};
use crate::text::Text;

/// How many runways the unit is told of an airport.
pub const RUNWAYS: usize = 12;

/// How many of its frequencies.
pub const SERVICES: usize = 40;

/// How many visual reporting points near an airport the unit is told.
pub const VRPS: usize = 20;

/// How many airport notices (NOTAMs) the unit is told.
pub const NOTAMS: usize = 8;

/// Surface weather and forecast text associated with an airport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AirportWeather {
    /// Latest METAR observation text, if received.
    pub metar: Option<Text<64>>,
    /// Latest TAF forecast text, if received.
    pub forecast: Option<Text<64>>,
}

/// All that is known of a waypoint. What is not is none, or has no signs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facts {
    /// It, and the way to it from the aircraft.
    pub place: Place,
    /// What stands beside its sign: who may land there, or what a range sends.
    pub what: Text<8>,
    /// The city it belongs to.
    pub city: Text<24>,
    /// The part of the world it is in.
    pub area: Text<16>,
    /// Magnetic variation there, degrees, east positive.
    pub variation_deg: f64,
    /// How far it is to be received, or what it marks.
    pub class: Text<16>,
    /// The frequency it sends on, kilohertz.
    pub khz: Option<u32>,
    /// The range nearest to an intersection, or the airport nearest to anything else that is
    /// none, and the way there from the waypoint.
    pub nearest: Option<Place>,
    /// More of an airport.
    pub airport: Option<AirportFacts>,
    /// More of a waypoint of the crew. None as well for one that is no longer in its store.
    pub user: Option<UserFacts>,
}

/// What is known of a waypoint of the crew besides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserFacts {
    /// Aircraft land there.
    pub is_airport: bool,
    /// How high it lies, feet.
    pub elevation_ft: Option<f64>,
    /// The nearest range, from which its place can be told.
    pub reference: Option<Reference>,
}

/// A waypoint from which the place of another is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reference {
    /// It.
    pub waypoint: Waypoint,
    /// The true bearing from it to the other.
    pub bearing: Direction,
    /// How far the other is.
    pub distance: Miles,
    /// How far to the east of the true north it has its own, degrees.
    pub variation_deg: f64,
}

/// A visual reporting point entry on the nearest-VRP list (sec. 7.2.9, fig. 7-16).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VrpEntry {
    /// The reporting point itself.
    pub waypoint: Waypoint,
    /// Its display name.
    pub name: Text<24>,
}

/// What is known of an airport besides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirportFacts {
    /// How high it lies, feet.
    pub elevation_ft: Option<f64>,
    /// The fuel that is sold there.
    pub fuel: Option<Text<16>>,
    /// How far its clocks are ahead of coordinated universal time, minutes.
    pub ahead_min: Option<i16>,
    /// Its runways.
    pub runways: [Option<RunwayFacts>; RUNWAYS],
    /// Its frequencies.
    pub services: [Option<Service>; SERVICES],
    /// Visual reporting points near it, nearest first (sec. 7.2.9).
    pub vrps: [Option<VrpEntry>; VRPS],
    /// Latest METAR and TAF reports for this airport.
    pub weather: AirportWeather,
    /// Active NOTAMs for this airport.
    pub notams: [Option<Text<64>>; NOTAMS],
}

/// A runway.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunwayFacts {
    /// The names of its two ends.
    pub ends: [Text<4>; 2],
    /// How long and how wide it is, feet.
    pub size_ft: [f64; 2],
    /// The word for what it is made of.
    pub surface: Text<8>,
    /// Which way the traffic turns to each of its ends.
    pub traffic: [Option<Traffic>; 2],
    /// Its lights.
    pub lights: Lights,
}

/// Which way the traffic pattern of a runway turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Traffic {
    /// To the left.
    Left,
    /// To the right.
    Right,
}

/// The lights of a runway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lights {
    /// Nobody has told.
    Unknown,
    /// It has none.
    None,
    /// They are on for part of the night.
    PartTime,
    /// They are on all night.
    FullTime,
    /// The crew switches them on with its radio.
    Piloted(Frequency),
}

/// A frequency of an airport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Service {
    /// What it is for.
    pub name: Text<24>,
    /// It.
    pub frequency: Frequency,
    /// Aircraft tell each other on it where they are (sec. 7.2.5).
    pub is_common: bool,
    /// What else is known of it.
    pub details: Option<Text<48>>,
}
