//! What the demonstration's database knows.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

mod charted;
mod coded;
mod country;
mod directory;
mod published;
mod surface;
mod terminal;

pub use coded::Procedure;
pub(super) use country::ring;

use super::{FIELD, FIELD_FT, LOCALIZER, VARIATION_DEG, VOR_KHZ, antenna};
use crate::earth::LatLon;
use crate::navdata::{
    Airport, AirportFrequency, AirportMark, Airspace, AirwayLeg, AirwayLevel, AltitudeLimit,
    ApproachGuidance, Database, DirectoryEntry, Edition, FixRole, Holds, Ident, NavDb, NavPoint,
    NavaidMark, Obstacle, PathPoint, PointKind, ProcedureHead, ProcedureKind, ProcedureLeg,
    SatelliteChannel, StationFacts, SurfacePart, TerminalChart, UserSymbol, place_name, region,
};

/// Height the final path crosses the threshold at, feet.
const CROSSING_FT: f64 = 50.0;
/// Angle of the final path, degrees.
const DESCENT_DEG: f64 = 3.0;

/// `text` as an identifier, which is empty where it is too long to be one.
#[must_use]
pub fn called(text: &str) -> Ident {
    Ident::new(text).unwrap_or_default()
}

/// A point of the world, by its true bearing and distance from the airport.
#[must_use]
pub fn point(ident: &str, kind: PointKind, course_deg: f64, nm: f64) -> NavPoint {
    NavPoint {
        ident: called(ident),
        name: place_name(&format!("{ident} POINT")),
        region: region("XX"),
        kind,
        at: FIELD.moved(course_deg, nm),
        elevation_ft: (kind == PointKind::Airport).then_some(FIELD_FT),
        khz: (kind == PointKind::Vor).then_some(VOR_KHZ),
        longest_runway_ft: (kind == PointKind::Airport).then_some(6_000.0),
        towered: false,
        symbol: UserSymbol::Waypoint,
    }
}

/// The databases of the demonstration, which are current in its year.
fn editions() -> Vec<Edition> {
    let current = |coverage: &str, holds| Edition {
        holds,
        coverage: coverage.to_owned(),
        cycle: "2701".to_owned(),
        effective: "01-JAN-2027".to_owned(),
        effective_utc_s: Some(1_798_761_600),
        expires: "31-DEC-2027".to_owned(),
        expires_utc_s: Some(1_830_211_200),
    };
    let terrain = Edition {
        holds: Holds::Terrain,
        coverage: "Terrain".to_owned(),
        ..Edition::default()
    };
    vec![
        current("Demonstration Country", Holds::Navigation),
        current("Terminal Charts", Holds::TerminalCharts),
        current("Airport Taxiways", Holds::Taxiways),
        current("Obstacles", Holds::Obstacles),
        terrain,
        current("Airport Directory", Holds::Directory),
        current("Low Enroute Charts", Holds::Charts),
    ]
}

/// One airport with a runway toward the east, its approaches, a station and an airway.
#[derive(Debug)]
pub struct World {
    /// The databases it stands for.
    pub editions: Vec<Edition>,
    /// The databases that are not installed.
    pub missing: Vec<Database>,
    /// Height of the ground from ten miles east on, feet.
    pub ridge_ft: f64,
    /// Obstacles.
    pub obstacles: Vec<Obstacle>,
    /// Airspaces.
    pub airspaces: Vec<Airspace>,
    /// Points besides the airport and what its procedures need.
    pub more: Vec<NavPoint>,
    /// Airports given whole besides those of the country.
    pub fields: Vec<Airport>,
    /// Legs of airways.
    pub airways: Vec<AirwayLeg>,
    /// How far magnetic north is east of true north, degrees.
    pub variation_deg: f64,
    /// Where the antennas of localizers stand, by what the localizers call themselves.
    pub localizers: Vec<(String, LatLon)>,
    /// Procedures given whole besides the airport's own.
    pub procedures: Vec<Procedure>,
    /// The path points of its approaches besides the airport's own, by their keys.
    pub path_points: Vec<(String, PathPoint)>,
    /// What the tables of its authority say of airports and stations is there too.
    pub published: bool,
    /// It has a directory of airports.
    pub directory: bool,
    /// Parts of the ground of airports besides the airport's own taxiways.
    pub ground: Vec<SurfacePart>,
    /// The ground rolls, and rises to hills in the west.
    pub hilly: bool,
    /// Height of the ground at a place, feet, instead of any of that.
    pub relief: Option<fn(LatLon) -> f64>,
    /// Where the height of the ground is not known: the middles of circles, and how far each
    /// reaches, nautical miles.
    pub uncharted: Vec<(LatLon, f64)>,
    /// The altitudes published for squares of one degree, by their south-west corners.
    pub grid: Vec<([i16; 2], f64)>,
}

impl Default for World {
    fn default() -> Self {
        Self {
            editions: editions(),
            missing: Vec::new(),
            ridge_ft: 0.0,
            obstacles: Vec::new(),
            airspaces: Vec::new(),
            more: Vec::new(),
            fields: Vec::new(),
            airways: Vec::new(),
            variation_deg: VARIATION_DEG,
            localizers: vec![(LOCALIZER.to_owned(), antenna())],
            procedures: Vec::new(),
            path_points: Vec::new(),
            published: false,
            directory: false,
            ground: Vec::new(),
            hilly: false,
            relief: None,
            uncharted: Vec::new(),
            grid: country::grid(),
        }
    }
}

impl World {
    fn points(&self) -> Vec<NavPoint> {
        let mut points = vec![
            point("KTST", PointKind::Airport, 0.0, 0.0),
            point("KFAR", PointKind::Airport, 0.0, 60.0),
            point("TSV", PointKind::Vor, 180.0, 10.0),
            point("ALPHA", PointKind::Fix, 270.0, 30.0),
            point("BRAVO", PointKind::Fix, 270.0, 20.0),
            point("CHARL", PointKind::Fix, 315.0, 25.0),
        ];
        points.extend(self.more.iter().cloned());
        points.extend(self.fields.iter().map(|field| field.point.clone()));
        points
    }

    /// Those that are wanted, the nearest first.
    fn nearest_of(&self, near: LatLon, is_wanted: impl Fn(&NavPoint) -> bool) -> Vec<NavPoint> {
        let mut found = self.points();
        found.retain(is_wanted);
        found.sort_by(|a, b| a.at.distance_nm(near).total_cmp(&b.at.distance_nm(near)));
        found
    }

    /// The same, with approaches whose legs are of many kinds.
    #[must_use]
    pub fn coded() -> Self {
        Self {
            procedures: coded::approaches(),
            ..Self::default()
        }
    }

    /// A country with towns, other airports, airways, airspaces and hills.
    #[must_use]
    pub fn country() -> Self {
        let mut world = Self {
            obstacles: country::obstacles(),
            airspaces: country::airspaces(),
            more: country::points(),
            hilly: true,
            directory: true,
            published: true,
            ..Self::default()
        };
        world.airways = charted::airways(&world.points());
        world
    }

    /// The points of the airway `route`, whether a chart shows it or not.
    fn way(&self, route: &str) -> Vec<NavPoint> {
        charted::way(route, &self.points())
    }
}

impl NavDb for World {
    fn editions(&self) -> Vec<Edition> {
        self.editions.clone()
    }
    fn missing(&self) -> Vec<Database> {
        self.missing.clone()
    }
    fn airport(&self, ident: &str) -> Option<Airport> {
        let mut fields = self.fields.iter();
        if let Some(field) = fields.find(|field| field.point.ident == ident) {
            return Some(field.clone());
        }
        let point = self
            .points()
            .into_iter()
            .find(|p| p.ident == ident && p.kind == PointKind::Airport)?;
        let mut airport = country::airport(point);
        if self.published {
            published::complete(&mut airport);
        } else {
            airport.time_zone = None;
        }
        Some(airport)
    }
    fn localizer(&self, ident: &str, _near: LatLon) -> Option<LatLon> {
        let mut localizers = self.localizers.iter();
        localizers
            .find(|(name, _)| name == ident)
            .map(|(_, at)| *at)
    }
    fn named(&self, ident: &str, near: LatLon) -> Vec<NavPoint> {
        self.nearest_of(near, |point| point.ident == ident)
    }
    fn starting_with(&self, prefix: &str, near: LatLon, limit: usize) -> Vec<NavPoint> {
        let mut found = self.nearest_of(near, |point| point.ident.starts_with(prefix));
        found.truncate(limit);
        found
    }
    fn searching(&self, text: &str, city: bool, near: LatLon, limit: usize) -> Vec<NavPoint> {
        let is_there = |point: &NavPoint| {
            let airport = self.airport(&point.ident);
            airport.is_some_and(|airport| airport.city.contains(text))
        };
        let is_named = |point: &NavPoint| point.name.contains(text);
        let is_it = |point: &NavPoint| {
            if city {
                is_there(point)
            } else {
                is_named(point)
            }
        };
        let mut found = self.nearest_of(near, is_it);
        found.truncate(limit);
        found
    }
    fn nearest(&self, kind: PointKind, near: LatLon, limit: usize) -> Vec<NavPoint> {
        let mut found = self.nearest_of(near, |point| point.kind == kind);
        found.truncate(limit);
        found
    }
    fn within(&self, corners: [LatLon; 2], kinds: &[PointKind], limit: usize) -> Vec<NavPoint> {
        let [low, high] = corners;
        let inside = |p: &NavPoint| {
            (low.lat_deg..=high.lat_deg).contains(&p.at.lat_deg)
                && (low.lon_deg..=high.lon_deg).contains(&p.at.lon_deg)
                && kinds.contains(&p.kind)
        };
        let points = self.points().into_iter().filter(inside);
        points.take(limit).collect()
    }
    fn airport_marks(&self, corners: [LatLon; 2], limit: usize) -> Vec<AirportMark> {
        let points = self.within(corners, &[PointKind::Airport], limit);
        let airports = points.iter().filter_map(|point| self.airport(&point.ident));
        let known = airports.map(|airport| {
            let instrument = airport.point.towered;
            airport.mark(Some(instrument))
        });
        known
            .chain(charted::others().filter(|_| self.hilly))
            .collect()
    }
    fn navaid_marks(&self, corners: [LatLon; 2], limit: usize) -> Vec<NavaidMark> {
        let points = self.within(corners, &[PointKind::Vor, PointKind::Ndb], limit);
        let stations = charted::stations().filter(|_| self.hilly);
        let mut marks: Vec<NavaidMark> = points.into_iter().map(charted::navaid).collect();
        if self.published {
            for mark in &mut marks {
                mark.kind = published::beacon(&mark.point, mark.kind);
            }
        }
        marks.extend(stations);
        marks
    }
    fn station(&self, point: &NavPoint) -> Option<StationFacts> {
        published::station(point).filter(|_| self.published)
    }
    fn has_directory(&self) -> bool {
        self.directory
    }
    fn directory(&self, ident: &str) -> Option<DirectoryEntry> {
        let known = self.directory && ident == "KTST";
        known.then(directory::entry)
    }
    fn terminal_charts(&self, ident: &str) -> Vec<TerminalChart> {
        if ident == "KTST" {
            terminal::charts()
        } else {
            Vec::new()
        }
    }
    fn airport_surface(&self, [low, high]: [LatLon; 2]) -> Vec<SurfacePart> {
        let near = (low.lat_deg..=high.lat_deg).contains(&FIELD.lat_deg)
            && (low.lon_deg..=high.lon_deg).contains(&FIELD.lon_deg);
        let own = if near { surface::parts() } else { Vec::new() };
        own.into_iter().chain(self.ground.iter().cloned()).collect()
    }
    fn procedures(&self, ident: &str) -> Vec<ProcedureHead> {
        let head = |key: &str, title: &str, guidance| ProcedureHead {
            key: key.to_owned(),
            title: title.to_owned(),
            kind: ProcedureKind::Approach,
            runway: Some("09".to_owned()),
            guidance,
            also: Vec::new(),
            transitions: vec!["ALPHA".to_owned()],
        };
        let mut heads = vec![
            head("I09", "ILS 09", ApproachGuidance::Ils),
            head("R09", "RNAV 09", ApproachGuidance::Lpv),
        ];
        let more = self.procedures.iter().filter(|more| more.airport == ident);
        heads.extend(more.map(|more| more.head.clone()));
        heads
    }
    fn procedure(&self, ident: &str, key: &str, transition: Option<&str>) -> Vec<ProcedureLeg> {
        let mut more = self.procedures.iter();
        if let Some(more) = more.find(|more| more.airport == ident && more.head.key == key) {
            let mut ways = more.ways.iter();
            let way = ways.find(|(name, _)| name.as_deref() == transition);
            return way.map(|(_, legs)| legs.clone()).unwrap_or_default();
        }
        let fix = |ident: &str, course, nm, role| {
            ProcedureLeg::to(point(ident, PointKind::Fix, course, nm), role)
        };
        let mut fixes = vec![
            fix("INTER", 270.0, 12.0, FixRole::Enroute),
            fix("FINAL", 270.0, 6.5, FixRole::Final),
            fix("RW09", 270.0, 0.5, FixRole::MissedApproachPoint),
            fix("MISSD", 90.0, 8.0, FixRole::Missed),
        ];
        // Fifty feet over the threshold, three degrees down.
        for to_runway in fixes
            .iter_mut()
            .filter(|it| it.leg.role == FixRole::MissedApproachPoint)
        {
            to_runway.leg.altitude = Some(AltitudeLimit::At(FIELD_FT + CROSSING_FT));
            to_runway.leg.angle_deg = Some(-DESCENT_DEG);
        }
        if transition.is_some() {
            fixes.insert(0, fix("ALPHA", 270.0, 30.0, FixRole::Initial));
        }
        fixes
    }
    fn path_point(&self, ident: &str, key: &str) -> Option<PathPoint> {
        let mut more = self.path_points.iter();
        if let Some((_, more)) = more.find(|(name, _)| ident == "KTST" && name == key) {
            return Some(*more);
        }
        (ident == "KTST" && key == "R09").then_some(PathPoint {
            threshold: FIELD.moved(270.0, 0.5),
            elevation_ft: FIELD_FT,
            beyond: FIELD.moved(90.0, 0.5),
            crossing_ft: CROSSING_FT,
            angle_deg: Some(DESCENT_DEG),
            half_width_ft: 350.0,
        })
    }
    fn satellite_channel(&self, ident: &str, key: &str) -> Option<SatelliteChannel> {
        (ident == "KTST" && key == "R09").then(|| SatelliteChannel {
            number: 90_109,
            ident: "W09A".to_owned(),
        })
    }
    fn airway_through(&self, route: &str, through: &str) -> Vec<NavPoint> {
        let points = self.way(route);
        if points.iter().any(|point| point.ident == through) {
            points
        } else {
            Vec::new()
        }
    }
    fn airway_legs(&self, _: LatLon, _: f64, level: AirwayLevel, _: usize) -> Vec<AirwayLeg> {
        let of_level = |leg: &&AirwayLeg| leg.level == level;
        self.airways.iter().filter(of_level).cloned().collect()
    }
    fn airway(&self, route: &str, from: &str, to: &str) -> Vec<NavPoint> {
        let mut points = self.way(route);
        let place = |ident: &str| points.iter().position(|point| point.ident == ident);
        let Some((first, last)) = place(from).zip(place(to)) else {
            return Vec::new();
        };
        if first <= last {
            points.truncate(last + 1);
            points.split_off(first)
        } else {
            points.truncate(first + 1);
            let mut back = points.split_off(last);
            back.reverse();
            back
        }
    }
    fn has_airspaces(&self) -> bool {
        !self.airspaces.is_empty()
    }
    fn airspaces(&self, _near: LatLon, _radius_nm: f64) -> Vec<Airspace> {
        self.airspaces.clone()
    }
    fn airspace_frequencies(&self, space: &Airspace) -> Vec<AirportFrequency> {
        let agency = space.agency.as_deref();
        agency.map_or_else(Vec::new, country::controllers)
    }
    fn obstacles(&self, _near: LatLon, _radius_nm: f64) -> Vec<Obstacle> {
        self.obstacles.clone()
    }
    fn terrain_ft(&self, at: LatLon) -> Option<f64> {
        let mut uncharted = self.uncharted.iter();
        if uncharted.any(|(middle, nm)| at.distance_nm(*middle) <= *nm) {
            return None;
        }
        if let Some(relief) = self.relief {
            return Some(relief(at));
        }
        if self.hilly {
            return Some(country::ground_ft(at));
        }
        let east = at.lon_deg > FIELD.moved(90.0, 10.0).lon_deg;
        Some(if east { self.ridge_ft } else { FIELD_FT })
    }
    fn grid_altitude_ft(&self, corner: [i16; 2]) -> Option<f64> {
        let mut squares = self.grid.iter();
        let square = squares.find(|(place, _)| *place == corner);
        square.map(|(_, altitude_ft)| *altitude_ft)
    }
    fn variation_deg(&self, _at: LatLon) -> f64 {
        self.variation_deg
    }
}
