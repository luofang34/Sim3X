//! What the avionics ask of a navigation database.
//!
//! The database belongs to the host: the avionics hold only the points of the flight
//! plan, copied out of it, so a plan stays flyable when the database changes under it.

mod airspace;
mod chart;
mod directory;
mod edition;
mod facts;
mod procedures;
mod stations;
mod surface;
mod terminal;
mod time_zone;

use alloc::string::String;
use alloc::vec::Vec;
pub use facts::{
    AirportCriteria, COMMON_TRAFFIC, FrequencyUse, FuelKind, RunwayLights, RunwaySurface, Site,
    Traffic, Usage, UserSymbol, WantedSurface,
};
use serde::{Deserialize, Serialize};

use crate::earth::LatLon;

pub use airspace::{Airspace, AirspaceClass};
pub use chart::{
    AirportMark, AirportSize, AirwayLeg, AirwayLevel, NavaidKind, NavaidMark, Surface,
};
pub use directory::{AirportService, DirectoryEntry};
pub use edition::{Database, Edition, Holds};
pub use procedures::{
    AltitudeLimit, ApproachGuidance, FixRole, PathPoint, ProcedureHead, ProcedureKind,
    ProcedureLeg, final_course,
};
pub use stations::{StationClass, StationFacts, Voice};
pub use surface::{SurfaceKind, SurfacePart};
pub use terminal::{ChartScale, TerminalChart, TerminalChartKind};
pub use time_zone::TimeZone;

/// What kind of point a waypoint is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PointKind {
    /// An airport.
    Airport,
    /// A VHF omnidirectional range, with or without distance measuring.
    Vor,
    /// A non-directional beacon.
    Ndb,
    /// A named intersection or area navigation fix.
    Fix,
    /// A visual reporting point.
    VisualPoint,
    /// A waypoint the pilot stored.
    User,
    /// A runway threshold.
    Runway,
    /// A city.
    City,
    /// An en route control centre's radio site; its frequency is the centre's.
    Centre,
    /// A flight service station's radio site.
    FlightService,
}

/// A point the database knows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NavPoint {
    /// The identifier.
    pub ident: String,
    /// The name, empty when it has none beyond the identifier.
    pub name: String,
    /// The region: state or country.
    pub region: String,
    /// What it is.
    pub kind: PointKind,
    /// Where it is.
    pub at: LatLon,
    /// Elevation above mean sea level, feet, where the database has one.
    pub elevation_ft: Option<f64>,
    /// The frequency of a navaid or a radio site, kilohertz.
    pub khz: Option<u32>,
    /// The longest runway of an airport, feet.
    pub longest_runway_ft: Option<f64>,
    /// An airport with a control tower.
    pub towered: bool,
    /// The symbol the pilot gave a stored waypoint.
    pub symbol: UserSymbol,
}

impl NavPoint {
    /// A place of which nothing but its identifier is known.
    #[must_use]
    pub const fn new(ident: String, kind: PointKind, at: LatLon) -> Self {
        Self {
            ident,
            name: String::new(),
            region: String::new(),
            kind,
            at,
            elevation_ft: None,
            khz: None,
            longest_runway_ft: None,
            towered: false,
            symbol: UserSymbol::Waypoint,
        }
    }

    /// Whether aircraft land there: an airport of the database, or a stored waypoint the
    /// pilot gave the symbol of one.
    #[must_use]
    pub fn is_airport(&self) -> bool {
        match self.kind {
            PointKind::Airport => true,
            PointKind::User => self.symbol == UserSymbol::Airport,
            _ => false,
        }
    }
}

/// What a frequency of an airport is for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AirportFrequency {
    /// The service: `Tower`, `Ground`, `ATIS` and so on, or a landing aid with its runway,
    /// `ILS 09`.
    pub service: String,
    /// The frequency, kilohertz.
    pub khz: u32,
    /// What a pilot can do on it.
    pub usable: FrequencyUse,
    /// The service works for part of the day.
    pub part_time: bool,
    /// What else is published: its call sign, its sector, its hours, remarks.
    pub notes: Vec<String>,
}

impl AirportFrequency {
    /// Whether it is a broadcast that a machine reads out all the time.
    #[must_use]
    pub fn is_automatic(&self) -> bool {
        let mut names = ["ATIS", "D-ATIS", "ASOS", "AWOS"].iter();
        names.any(|name| self.service.starts_with(name))
    }

    /// Whether a tower adds to it what the crew needs to land.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.service.starts_with("ATIS") || self.service.starts_with("D-ATIS")
    }
}

/// One end of a runway.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunwayEnd {
    /// The designator, `09L`.
    pub ident: String,
    /// The landing threshold.
    pub threshold: LatLon,
    /// True landing course, degrees.
    pub course_deg: f64,
    /// Threshold elevation above mean sea level, feet.
    pub elevation_ft: f64,
    /// Displaced threshold, feet.
    pub displaced_ft: f64,
    /// Which way the traffic pattern to it turns, where the database says.
    pub traffic: Option<Traffic>,
}

/// A runway.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Runway {
    /// Length, feet.
    pub length_ft: f64,
    /// Width, feet.
    pub width_ft: f64,
    /// What it is made of.
    pub surface: RunwaySurface,
    /// Its edge lights.
    pub lights: RunwayLights,
    /// The two ends.
    pub ends: [RunwayEnd; 2],
}

/// Everything the database has on an airport.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Airport {
    /// The airport as a point.
    pub point: NavPoint,
    /// The city it serves.
    pub city: String,
    /// Who may use it.
    pub usage: Usage,
    /// What lands there.
    pub site: Site,
    /// Whether fuel is sold there, where the database says.
    pub fuel: Option<bool>,
    /// The kinds of fuel, where the database tells them.
    pub fuels: Vec<FuelKind>,
    /// Its runways, longest first.
    pub runways: Vec<Runway>,
    /// Its frequencies, those of its landing aids last.
    pub frequencies: Vec<AirportFrequency>,
    /// The time its clocks show, where the database says.
    pub time_zone: Option<TimeZone>,
}

/// An obstacle on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Obstacle {
    /// Where it stands.
    pub at: LatLon,
    /// Height of its top above mean sea level, feet.
    pub top_msl_ft: f64,
    /// Its height above the ground, feet.
    pub height_ft: f64,
    /// It is lighted.
    pub lighted: bool,
}

/// How far away the nearest airports may be, nautical miles.
pub const NEAREST_NM: f64 = 200.0;

/// A navigation database.
pub trait NavDb {
    /// The database's editions, one row per kind of data.
    fn editions(&self) -> Vec<Edition>;
    /// The databases that are not installed; none by default.
    fn missing(&self) -> Vec<Database> {
        Vec::new()
    }
    /// The airport `ident`.
    fn airport(&self, ident: &str) -> Option<Airport>;
    /// The points called exactly `ident`, nearest to `near` first.
    fn named(&self, ident: &str, near: LatLon) -> Vec<NavPoint>;
    /// Up to `limit` points whose identifier starts with `prefix`, nearest first.
    fn starting_with(&self, prefix: &str, near: LatLon, limit: usize) -> Vec<NavPoint>;
    /// Up to `limit` points whose name or city contains `text`, nearest first.
    fn searching(&self, text: &str, city: bool, near: LatLon, limit: usize) -> Vec<NavPoint>;
    /// Up to `limit` points of `kind`, nearest first.
    fn nearest(&self, kind: PointKind, near: LatLon, limit: usize) -> Vec<NavPoint>;
    /// The airports within `radius_nm` of a place that have a known runway, nearest first.
    fn airports_within(&self, near: LatLon, radius_nm: f64) -> Vec<NavPoint> {
        let mut points = self.nearest(PointKind::Airport, near, usize::MAX);
        points.retain(|point| point.at.distance_nm(near) <= radius_nm);
        points
    }
    /// The airports within `radius_nm` of a place where an aeroplane might be put down,
    /// nearest first: also those of which no more is known than how long their longest
    /// runway is.
    fn landings_within(&self, near: LatLon, radius_nm: f64) -> Vec<NavPoint> {
        self.airports_within(near, radius_nm)
    }
    /// What the runways of the airport `ident` are made of, also where the database has not
    /// the runways themselves.
    fn surface(&self, _ident: &str) -> Surface {
        Surface::Unknown
    }
    /// Up to `limit` of the airports within [`NEAREST_NM`] that `criteria` admit, nearest
    /// first, however many nearer ones they do not.
    fn nearest_airports(
        &self,
        near: LatLon,
        criteria: &AirportCriteria,
        limit: usize,
    ) -> Vec<Airport> {
        let points = self.airports_within(near, NEAREST_NM);
        let airports = points.iter().filter_map(|point| self.airport(&point.ident));
        let admitted = airports.filter(|airport| criteria.admit(airport));
        admitted.take(limit).collect()
    }
    /// The points of `kinds` between the south-west and north-east corners, the more
    /// important first, up to `limit`.
    fn within(&self, corners: [LatLon; 2], kinds: &[PointKind], limit: usize) -> Vec<NavPoint>;
    /// The airports between the south-west and north-east corners as a chart marks them,
    /// heliports and seaplane bases among them, the more important first, up to `limit`.
    fn airport_marks(&self, corners: [LatLon; 2], limit: usize) -> Vec<AirportMark> {
        let points = self.within(corners, &[PointKind::Airport], limit);
        let airports = points.iter().filter_map(|point| self.airport(&point.ident));
        airports
            .map(|airport| {
                let procedures = self.procedures(&airport.point.ident);
                let mut kinds = procedures.iter().map(|procedure| procedure.kind);
                AirportMark::of(&airport, kinds.any(|kind| kind == ProcedureKind::Approach))
            })
            .collect()
    }
    /// The navaids between two corners as a chart marks them, the more important first, up
    /// to `limit`.
    fn navaid_marks(&self, corners: [LatLon; 2], limit: usize) -> Vec<NavaidMark> {
        let points = self.within(corners, &[PointKind::Vor, PointKind::Ndb], limit);
        points.into_iter().map(NavaidMark::of).collect()
    }
    /// What is known of the navaid or radio site `point` beyond the point itself.
    fn station(&self, _point: &NavPoint) -> Option<StationFacts> {
        None
    }
    /// Where the antenna of the localizer `ident` stands, of several that nearest to `near`.
    fn localizer(&self, _ident: &str, _near: LatLon) -> Option<LatLon> {
        None
    }
    /// Whether there is a directory of airports.
    fn has_directory(&self) -> bool {
        false
    }
    /// What the directory says of the airport `ident`.
    fn directory(&self, _ident: &str) -> Option<DirectoryEntry> {
        None
    }
    /// The terminal charts of the airport `ident`, in the order a list has them.
    fn terminal_charts(&self, _ident: &str) -> Vec<TerminalChart> {
        Vec::new()
    }
    /// The taxiways, ramps, hot spots and hold lines between two corners.
    fn airport_surface(&self, _corners: [LatLon; 2]) -> Vec<SurfacePart> {
        Vec::new()
    }
    /// The procedures of the airport `ident`.
    fn procedures(&self, ident: &str) -> Vec<ProcedureHead>;
    /// The legs of the procedure `key` at `ident` flown from `transition`; without one, from
    /// vectors to its final course. None where one of them cannot be read.
    fn procedure(&self, ident: &str, key: &str, transition: Option<&str>) -> Vec<ProcedureLeg>;
    /// The path point of the approach `key` at `ident`, where the database has one that can be
    /// read.
    fn path_point(&self, _ident: &str, _key: &str) -> Option<PathPoint> {
        None
    }
    /// Every point of the airway `route` that passes `through`, in order along it.
    fn airway_through(&self, route: &str, through: &str) -> Vec<NavPoint>;
    /// The legs of the airways of `level` with an end within `radius_nm` of a place, up to
    /// `limit`.
    fn airway_legs(
        &self,
        near: LatLon,
        radius_nm: f64,
        level: AirwayLevel,
        limit: usize,
    ) -> Vec<AirwayLeg>;
    /// The points of the airway `route` from `from` to `to`, both included.
    fn airway(&self, route: &str, from: &str, to: &str) -> Vec<NavPoint>;
    /// The airspaces within `radius_nm` of a place.
    fn airspaces(&self, near: LatLon, radius_nm: f64) -> Vec<Airspace>;
    /// The frequencies of whoever controls an airspace of this database, those most likely
    /// to be of use first; none when it does not say.
    fn airspace_frequencies(&self, space: &Airspace) -> Vec<AirportFrequency>;
    /// The obstacles within `radius_nm` of a place.
    fn obstacles(&self, near: LatLon, radius_nm: f64) -> Vec<Obstacle>;
    /// Terrain height above mean sea level, feet, where the database has it.
    fn terrain_ft(&self, at: LatLon) -> Option<f64>;
    /// The altitude above mean sea level, feet, that is published to clear the square of one
    /// degree with this south-west corner, whole degrees of latitude and longitude.
    fn grid_altitude_ft(&self, _corner: [i16; 2]) -> Option<f64> {
        None
    }
    /// Magnetic variation, degrees, east positive.
    fn variation_deg(&self, at: LatLon) -> f64;
}

/// A database with nothing in it.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmptyNavDb;

impl NavDb for EmptyNavDb {
    fn editions(&self) -> Vec<Edition> {
        Vec::new()
    }
    fn missing(&self) -> Vec<Database> {
        use Database::{Navigation, Obstacle, Terrain};
        [Navigation, Terrain, Obstacle].to_vec()
    }
    fn airport(&self, _ident: &str) -> Option<Airport> {
        None
    }
    fn named(&self, _ident: &str, _near: LatLon) -> Vec<NavPoint> {
        Vec::new()
    }
    fn starting_with(&self, _prefix: &str, _near: LatLon, _limit: usize) -> Vec<NavPoint> {
        Vec::new()
    }
    fn searching(&self, _text: &str, _city: bool, _near: LatLon, _limit: usize) -> Vec<NavPoint> {
        Vec::new()
    }
    fn nearest(&self, _kind: PointKind, _near: LatLon, _limit: usize) -> Vec<NavPoint> {
        Vec::new()
    }
    fn within(&self, _corners: [LatLon; 2], _kinds: &[PointKind], _limit: usize) -> Vec<NavPoint> {
        Vec::new()
    }
    fn procedures(&self, _ident: &str) -> Vec<ProcedureHead> {
        Vec::new()
    }
    fn procedure(&self, _: &str, _: &str, _: Option<&str>) -> Vec<ProcedureLeg> {
        Vec::new()
    }
    fn airway_through(&self, _route: &str, _through: &str) -> Vec<NavPoint> {
        Vec::new()
    }
    fn airway_legs(&self, _: LatLon, _: f64, _: AirwayLevel, _: usize) -> Vec<AirwayLeg> {
        Vec::new()
    }
    fn airway(&self, _route: &str, _from: &str, _to: &str) -> Vec<NavPoint> {
        Vec::new()
    }
    fn airspaces(&self, _near: LatLon, _radius_nm: f64) -> Vec<Airspace> {
        Vec::new()
    }
    fn airspace_frequencies(&self, _space: &Airspace) -> Vec<AirportFrequency> {
        Vec::new()
    }
    fn obstacles(&self, _near: LatLon, _radius_nm: f64) -> Vec<Obstacle> {
        Vec::new()
    }
    fn terrain_ft(&self, _at: LatLon) -> Option<f64> {
        None
    }
    fn variation_deg(&self, _at: LatLon) -> f64 {
        0.0
    }
}
