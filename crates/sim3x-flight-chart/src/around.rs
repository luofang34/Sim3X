//! What the database knows around a map, asked again only when it no longer holds.

use std::collections::BTreeMap;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{
    Airport, AirportMark, Airspace, AirwayLeg, AirwayLevel, Ident, NavDb, NavPoint, NavaidMark,
    Obstacle, PointKind, Surface, SurfaceKind, SurfacePart,
};
use sim3x_chart::airports::RunwayEnd;
use sim3x_chart::airspace;
use sim3x_chart::airways::Airway;
use sim3x_chart::points::Points;

use crate::known::main_course;

/// Seconds what is on the map holds.
const MAP_S: f64 = 10.0;
/// The most of each kind on the map.
const AIRPORTS: usize = 90;
const NAVAIDS: usize = 40;
const FIXES: usize = 80;
const VISUAL_POINTS: usize = 30;
const AIRWAY_LEGS: usize = 300;
/// The part of half the map's width an airspace must span to be seen.
const VISIBLE: f64 = 0.03;

/// What a map shows at its range. The rules for it are those of its unit.
pub trait Wanted: PartialEq {
    /// Whether airports of any size are shown.
    fn airports(&self) -> bool;
    /// Whether this one of them is.
    fn airport(&self, mark: &AirportMark) -> bool;
    /// Whether anything is shown for which an airport's runways must be known.
    fn runways(&self) -> bool;
    /// Whether navaids of any kind are shown.
    fn navaids(&self) -> bool;
    /// Whether this one of them is.
    fn navaid(&self, mark: &NavaidMark) -> bool;
    /// Whether fixes or visual reporting points are shown.
    fn place(&self, kind: PointKind) -> bool;
    /// Whether airways of this level are shown.
    fn airways(&self, level: AirwayLevel) -> bool;
    /// Whether this airspace is shown.
    fn airspace(&self, space: &Airspace) -> bool;
    /// Whether obstacles are shown.
    fn obstacles(&self) -> bool;
    /// Whether an airport's taxiways, aprons and buildings are shown.
    fn diagrams(&self) -> bool;
}

/// What is on the map of a unit whose rules are `S`.
#[derive(Debug, Clone)]
pub struct Around<S> {
    key: Option<([i64; 2], f64, S)>,
    at_s: f64,
    /// The airports by what a chart marks them with.
    pub marks: Vec<AirportMark>,
    /// The true courses of the longest runways of those that a stroke marks one on, by their
    /// identifiers.
    courses: BTreeMap<String, f64>,
    /// The same airports whole, where the map shows their runways.
    pub airports: Vec<Airport>,
    /// The navaids by what a chart marks them with.
    pub navaids: Vec<NavaidMark>,
    /// Intersections and visual reporting points.
    pub fixes: Vec<NavPoint>,
    /// The low ones first.
    pub airways: Vec<AirwayLeg>,
    /// The airspaces that are wide enough to be seen.
    pub airspaces: Vec<Airspace>,
    /// What stands high above the ground.
    pub obstacles: Vec<Obstacle>,
    /// The ground of the airports, where the map shows it.
    pub surface: Vec<SurfacePart>,
}

impl<S> Default for Around<S> {
    fn default() -> Self {
        Self {
            key: None,
            at_s: 0.0,
            marks: Vec::new(),
            courses: BTreeMap::new(),
            airports: Vec::new(),
            navaids: Vec::new(),
            fixes: Vec::new(),
            airways: Vec::new(),
            airspaces: Vec::new(),
            obstacles: Vec::new(),
            surface: Vec::new(),
        }
    }
}

impl<S: Wanted + Copy> Around<S> {
    /// Asks `db` again for what `shows` lets a map show that reaches so many nautical miles from
    /// its centre, when it is no longer known. `now_s` is any clock in seconds.
    pub fn refresh(
        &mut self,
        (centre, reach_nm): (LatLon, f64),
        shows: S,
        db: &dyn NavDb,
        now_s: f64,
    ) {
        // The place in tenths of the range, so small moves ask nothing.
        let step_deg = (reach_nm / 60.0 / 4.0).max(1e-4);
        let place = [
            (centre.lat_deg / step_deg).round() as i64,
            (centre.lon_deg / step_deg).round() as i64,
        ];
        let key = Some((place, reach_nm, shows));
        if key == self.key && now_s - self.at_s < MAP_S {
            return;
        }
        self.key = key;
        self.at_s = now_s;
        // Past the corners, so a turn of the map uncovers nothing empty.
        let reach = reach_nm * 1.8;
        let corners =
            [225.0, 45.0].map(|course| centre.moved(course, reach * std::f64::consts::SQRT_2));
        self.airways = [AirwayLevel::Low, AirwayLevel::High]
            .into_iter()
            .filter(|level| shows.airways(*level))
            .flat_map(|level| db.airway_legs(centre, reach, level, AIRWAY_LEGS))
            .collect();
        self.ask_points(corners, &shows, db);
        self.airspaces = db.airspaces(centre, reach);
        self.airspaces
            .retain(|space| shows.airspace(space) && spans(&space.outline) > reach_nm * VISIBLE);
        self.obstacles = if shows.obstacles() {
            db.obstacles(centre, reach)
        } else {
            Vec::new()
        };
        self.surface = if shows.diagrams() {
            db.airport_surface(corners)
        } else {
            Vec::new()
        };
    }

    fn ask_points(&mut self, corners: [LatLon; 2], shows: &S, db: &dyn NavDb) {
        self.marks = if shows.airports() {
            db.airport_marks(corners, AIRPORTS)
        } else {
            Vec::new()
        };
        self.marks.retain(|mark| shows.airport(mark));
        let paved = self.marks.iter();
        let paved = paved.filter(|mark| mark.surface == Surface::Hard);
        let known = paved.filter_map(|mark| {
            let ident = &mark.point.ident;
            let course = main_course(&db.airport(ident)?)?;
            Some((ident.to_string(), course))
        });
        self.courses = known.collect();
        self.airports = if shows.runways() {
            let idents = self.marks.iter().map(|mark| &mark.point.ident);
            idents.filter_map(|ident| db.airport(ident)).collect()
        } else {
            Vec::new()
        };
        // A map of airways shows the points they lead through.
        let mut through: Vec<&NavPoint> = self.airways.iter().flat_map(|leg| &leg.ends).collect();
        through.sort_unstable_by_key(|point| &point.ident);
        through.dedup_by_key(|point| &point.ident);
        let is_through = |ident: &Ident| {
            let found = through.binary_search_by_key(&ident, |point| &point.ident);
            found.is_ok()
        };
        self.navaids = if shows.navaids() || !through.is_empty() {
            db.navaid_marks(corners, NAVAIDS)
        } else {
            Vec::new()
        };
        self.navaids
            .retain(|mark| shows.navaid(mark) || is_through(&mark.point.ident));
        let kinds = [
            (PointKind::VisualPoint, VISUAL_POINTS),
            (PointKind::Fix, FIXES),
        ];
        self.fixes = kinds
            .into_iter()
            .filter(|(kind, _)| shows.place(*kind))
            .flat_map(|(kind, limit)| db.within(corners, &[kind], limit))
            .filter(|point| !is_through(&point.ident))
            .collect();
        let fixes = through.iter().filter(|point| point.kind == PointKind::Fix);
        self.fixes.extend(fixes.map(|point| (*point).clone()));
    }
}

/// The same, lent as it is drawn.
impl<S> Around<S> {
    /// The points, with those `stored` by the crew.
    #[must_use]
    pub fn points<'a>(&'a self, stored: &'a [NavPoint]) -> Points<'a> {
        Points {
            airports: &self.marks,
            navaids: &self.navaids,
            fixes: &self.fixes,
            stored,
        }
    }

    /// The legs of the airways.
    pub fn legs(&self) -> impl Iterator<Item = Airway<'_>> {
        self.airways.iter().map(|leg| Airway {
            route: &leg.route,
            level: leg.level,
            ends: leg.ends.each_ref().map(|end| end.at),
        })
    }

    /// The airspaces.
    pub fn spaces(&self) -> impl Iterator<Item = airspace::Airspace<'_>> {
        self.airspaces.iter().map(|space| airspace::Airspace {
            class: space.class,
            floor_ft: space.floor_ft,
            ceiling_ft: space.ceiling_ft,
            outline: &space.outline,
        })
    }

    /// The ends of the runways of this `airport`, if they are known.
    pub fn runway_ends(&self, airport: Option<&NavPoint>) -> impl Iterator<Item = RunwayEnd<'_>> {
        let is_it = |known: &&Airport| airport.is_some_and(|it| it.ident == known.point.ident);
        let found = self.airports.iter().find(is_it).into_iter();
        let runways = found.flat_map(|airport| &airport.runways);
        runways.flat_map(|runway| runway.lent().ends)
    }

    /// The true course of the longest runway of the airport `ident` on the map, where one is
    /// marked with a stroke.
    #[must_use]
    pub fn main_course(&self, ident: &str) -> Option<f64> {
        self.courses.get(ident).copied()
    }

    /// Whether the database has letters for the taxiways on the map.
    #[must_use]
    pub fn has_taxiway_names(&self) -> bool {
        let mut parts = self.surface.iter();
        parts.any(|part| part.kind == SurfaceKind::TaxiwayName)
    }

    /// Every point on the map.
    pub fn points_shown(&self) -> impl Iterator<Item = &NavPoint> {
        let airports = self.marks.iter().map(|mark| &mark.point);
        let navaids = self.navaids.iter().map(|mark| &mark.point);
        airports.chain(navaids).chain(&self.fixes)
    }
}

/// About how far an outline spans, nautical miles.
fn spans(outline: &[LatLon]) -> f64 {
    let Some(first) = outline.first() else {
        return 0.0;
    };
    let far = |at: &LatLon| {
        let east = (at.lon_deg - first.lon_deg) * first.lat_deg.to_radians().cos();
        (at.lat_deg - first.lat_deg).hypot(east) * 60.0
    };
    outline.iter().map(far).fold(0.0, f64::max)
}
