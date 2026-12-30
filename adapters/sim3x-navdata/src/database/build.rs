//! The database made of its parts.

use std::path::PathBuf;

use flightbag_core::{AirportDatabase, SimWptIndex};
use flightdeck_map::cifp::CifpDatabase;
use sim3x_avionics::navdata::{Database, Edition, Holds, NavaidMark};
use world_core::DecimalYear;

use super::Sim3xNavDb;
use super::airport_parts::AirportParts;
use crate::airports;
use crate::airspace::{Airspaces, areas_edition};
use crate::airways::Airways;
use crate::archive::{Archive, OnDisk};
use crate::directory::Directory;
use crate::editions::{self, coverage};
use crate::error::NavDataError;
use crate::landings::Landings;
use crate::left_out::LeftOut;
use crate::navaids;
use crate::obstacles::Obstacles;
use crate::off_route::OffRoute;
use crate::parts::Parts;
use crate::places::{Place, Places};
use crate::procedures::{ProcedureText, Procedures};
use crate::published::Published;
use crate::zones::Zones;

/// The years the magnetic model holds for. Outside them its nearest year is used.
const MAGNETIC_YEARS: [f64; 2] = [2025.0, 2029.99];

/// The points of all the sources, and what of them had no room.
struct Points {
    places: Vec<Place>,
    marks: Vec<NavaidMark>,
    landings: Landings,
    left_out: LeftOut,
}

impl Points {
    /// Reads them, and tells the log what had no room.
    fn read(
        pack: Option<&SimWptIndex>,
        airports: &AirportDatabase,
        published: Option<&Published>,
    ) -> Self {
        let mut left_out = LeftOut::default();
        let supplement = navaids::supplement(pack, airports, published, &mut left_out);
        let landings = pack.map_or_else(Landings::default, |pack| {
            Landings::read(pack, airports, &mut left_out)
        });
        let mut places: Vec<_> = airports::places(airports, &mut left_out).collect();
        places.extend(supplement.places);
        left_out.log();
        Self {
            places,
            marks: supplement.marks,
            landings,
            left_out,
        }
    }
}

impl Sim3xNavDb {
    /// The database of the parts that can be read, and what is wrong with the others.
    pub(super) fn build(parts: Parts) -> (Self, Vec<NavDataError>) {
        let mut problems = Vec::new();
        let mut editions: Vec<Edition> =
            editions::of_airports(&parts.airports).into_iter().collect();

        let pack = parts.waypoints.and_then(|bytes| {
            let read = SimWptIndex::from_bytes(&bytes);
            let read = read.ok_or(NavDataError::Waypoints { bytes: bytes.len() });
            sound(read, &mut problems)
        });
        let directory = parts
            .airport_directory
            .and_then(|bytes| sound(Directory::read(bytes), &mut problems));
        let published = directory.as_ref().and_then(Directory::published);
        if pack.is_some() {
            let cycle = parts.waypoint_cycle.unwrap_or_default();
            editions.push(editions::of_cycle(coverage::WAYPOINTS, &cycle));
        }
        let points = Points::read(pack.as_ref(), &parts.airports, published);

        let off_route = parts.service_levels.as_deref().map(OffRoute::read);
        let (procedures, airways) = procedures(
            [parts.procedures, parts.service_levels],
            (&mut problems, &mut editions),
        );
        let airspaces = airspaces(
            [parts.airspace, parts.airspace_areas],
            parts.area_cycle.as_deref(),
            (&mut problems, &mut editions),
        );
        let of_directory = |read: &Directory| read.edition(parts.directory_cycle.as_deref());
        editions.extend(directory.as_ref().map(of_directory));
        let drawn_files = parts.drawn_charts.iter().rev().map(|(_, path)| path);
        let chart_files = parts.terminal_charts.iter().chain(drawn_files);
        let chart_files = chart_files.cloned().collect();
        let airports_have = AirportParts::read(
            [parts.airport_surface, parts.terminal_charts],
            directory,
            (&mut problems, &mut editions),
        );
        let obstacles = parts
            .obstacles
            .and_then(|text| sound(Obstacles::read(&text), &mut problems))
            .inspect(|read| editions.push(read.edition()));
        editions.extend(parts.drawn_charts.into_iter().filter_map(drawn));
        if parts.terrain.is_some() {
            editions.push(editions::of_no_date("Terrain").holding(Holds::Terrain));
        }

        let missing = missing([
            (Database::Navigation, pack.is_some()),
            (Database::Terrain, parts.terrain.is_some()),
            (Database::Obstacle, obstacles.is_some()),
        ]);
        let db = Self {
            places: Places::new(points.places),
            landings: points.landings,
            navaids: points.marks.into(),
            comms: pack.and_then(|pack| pack.comms().cloned()),
            procedures,
            airways,
            airspaces,
            airports_have,
            zones: Zones::embedded(),
            obstacles: obstacles.unwrap_or_default(),
            off_route: off_route.unwrap_or_default(),
            terrain: parts.terrain,
            year: magnetic_year(parts.date_unix_s, &parts.airports),
            editions,
            missing,
            chart_files,
            left_out: points.left_out,
            airports: parts.airports,
        };
        (db, problems)
    }
}

/// Those of the databases that are not installed.
fn missing(installed: [(Database, bool); 3]) -> Vec<Database> {
    let absent = installed.into_iter().filter(|(_, there)| !there);
    absent.map(|(database, _)| database).collect()
}

/// The edition of charts that are not drawn here. The map engine tells what is wrong with an
/// archive it cannot draw.
fn drawn((called, path): (String, PathBuf)) -> Option<Edition> {
    let archive = Archive::open_blocking(OnDisk::at(&path)).ok()?;
    let cycle = archive.cycle_blocking().ok()?;
    Some(editions::of_cycle(&called, &cycle).holding(Holds::Charts))
}

/// Keeps what was read, or sets aside why it was not.
pub(super) fn sound<T>(
    read: Result<T, NavDataError>,
    problems: &mut Vec<NavDataError>,
) -> Option<T> {
    read.map_err(|problem| problems.push(problem)).ok()
}

/// The year whose magnetic field is used: that of `date`, or that of the airports.
fn magnetic_year(date: Option<i64>, airports: &AirportDatabase) -> DecimalYear {
    let [first, last] = MAGNETIC_YEARS;
    let date = date.or_else(|| editions::airports_effective(airports));
    let year = date.map(|date| DecimalYear::from_unix_seconds(date).0);
    DecimalYear(year.unwrap_or(first).clamp(first, last))
}

/// The procedures and the airways of a pack, with what the text it was compiled from says
/// beyond it.
fn procedures(
    [pack, text]: [Option<Vec<u8>>; 2],
    (problems, editions): (&mut Vec<NavDataError>, &mut Vec<Edition>),
) -> (Option<Procedures>, Airways) {
    let text = text.and_then(|text| sound(ProcedureText::read(&text), problems));
    let read = pack.and_then(|bytes| sound(read_procedures(bytes), problems));
    let Some((pack, airways)) = read else {
        return Default::default();
    };
    let cycle = pack.metadata().airac_code;
    let text = text.and_then(|read| sound(read.of_cycle(&cycle), problems));
    editions.push(editions::of_cycle(coverage::PROCEDURES, &cycle));
    (Some(Procedures::new(pack, text)), airways)
}

/// The airspace of an archive and that of the areas beside it, which a manifest says are of
/// `cycle`.
fn airspaces(
    [archive, areas]: [Option<Vec<u8>>; 2],
    cycle: Option<&str>,
    (problems, editions): (&mut Vec<NavDataError>, &mut Vec<Edition>),
) -> Airspaces {
    let mut airspaces = archive
        .and_then(|bytes| sound(Airspaces::read(&bytes), problems))
        .inspect(|read| editions.push(editions::of_cycle(coverage::AIRSPACE, read.cycle())))
        .unwrap_or_default();
    let areas = areas.and_then(|json| sound(airspaces.add_areas(&json), problems));
    editions.extend(areas.map(|day| areas_edition(&day, cycle)));
    airspaces
}

/// Reads a pack of procedures and airways.
pub(crate) fn read_procedures(bytes: Vec<u8>) -> Result<(CifpDatabase, Airways), NavDataError> {
    let size = bytes.len();
    let airways = Airways::read(&bytes);
    CifpDatabase::from_bytes(bytes)
        .zip(airways)
        .ok_or(NavDataError::Procedures { bytes: size })
}
