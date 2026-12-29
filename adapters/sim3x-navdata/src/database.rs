//! The database itself: one value over all the parts.

mod airport_parts;
mod build;
#[cfg(test)]
mod real_files;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use flightbag_core::{AirportDatabase, CommIndex};
use sim3x_avionics::earth::{FEET_PER_METRE, LatLon};
use sim3x_avionics::navdata::{
    Airport, AirportCriteria, AirportFrequency, AirportMark, Airspace, AirwayLeg, AirwayLevel,
    Database, DirectoryEntry, Edition, Ident, NEAREST_NM, NavDb, NavPoint, NavaidMark, Obstacle,
    PathPoint, PointKind, ProcedureHead, ProcedureLeg, SatelliteChannel, StationFacts, Surface,
    SurfacePart, TerminalChart,
};
use world_core::{DecimalYear, GeodeticPosition};

use crate::airports;
use crate::airspace::Airspaces;
use crate::airways::{AirwayFix, Airways};
use crate::directory::Directory;
use crate::error::NavDataError;
use crate::grid::Bounds;
use crate::landings::Landings;
use crate::left_out::LeftOut;
use crate::marks::Navaids;
use crate::obstacles::Obstacles;
use crate::off_route::OffRoute;
use crate::parts::Parts;
use crate::places::Places;
use crate::procedures::{Procedures, PublishedLeg, Step};
use crate::published::Published;
use crate::terrain::{TerrainHeights, is_ground};
use crate::zones::Zones;
use airport_parts::AirportParts;
pub(crate) use build::read_procedures;

/// The navigation database of the Sim3X flight deck. See the crate for what it holds.
///
/// ```no_run
/// use sim3x_avionics::earth::LatLon;
/// use sim3x_avionics::navdata::NavDb;
/// use sim3x_navdata::Sim3xNavDb;
///
/// let db = Sim3xNavDb::open(&["target/ipad-bundle-resources".into()]);
/// let approaches = db.procedures("KILG");
/// let near = db.nearest(sim3x_avionics::navdata::PointKind::Airport, LatLon::new(39.7, -75.6), 5);
/// ```
#[derive(Clone)]
pub struct Sim3xNavDb {
    airports: Arc<AirportDatabase>,
    places: Places,
    landings: Landings,
    navaids: Navaids,
    comms: Option<CommIndex>,
    procedures: Option<Procedures>,
    airways: Airways,
    airspaces: Airspaces,
    airports_have: AirportParts,
    zones: Zones,
    obstacles: Obstacles,
    off_route: OffRoute,
    terrain: Option<Arc<dyn TerrainHeights>>,
    year: DecimalYear,
    editions: Vec<Edition>,
    missing: Vec<Database>,
    chart_files: Vec<PathBuf>,
    pub(crate) left_out: LeftOut,
}

impl std::fmt::Debug for Sim3xNavDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sim3xNavDb")
            .field("airports", &self.airports.len())
            .field("airspaces", &self.airspaces.len())
            .field("obstacles", &self.obstacles.len())
            .field("terrain", &self.terrain.is_some())
            .field("editions", &self.editions)
            .field("left_out", &self.left_out)
            .finish_non_exhaustive()
    }
}

impl Default for Sim3xNavDb {
    /// The database of the embedded airports alone.
    fn default() -> Self {
        Self::build(Parts::default()).0
    }
}

impl Sim3xNavDb {
    /// Builds a database from `parts`.
    ///
    /// # Errors
    ///
    /// A part that is given is damaged, or the service levels are of another cycle than
    /// the procedures. The error is that of the first such part.
    pub fn new(parts: Parts) -> Result<Self, NavDataError> {
        let (db, problems) = Self::build(parts);
        problems.into_iter().next().map_or(Ok(db), Err)
    }

    /// Builds a database from the files in `directories`, each taken from the first that
    /// has it: `nasr_waypoints.bin`, `cifp_procedures.bin`, `airspace.pmtiles`,
    /// `airspace_areas.json`, `airport_surface.pmtiles`, `airport_directory.bin`,
    /// `terminal_charts.pmtiles`, and the FAA's own `FAACIFP18` and `DOF.DAT`. What is
    /// missing or damaged is logged, and the database does without it.
    #[must_use]
    pub fn open(directories: &[PathBuf]) -> Self {
        Self::from_parts_that_read(Parts::find(directories))
    }

    /// Builds a database from those of `parts` that are sound, and logs the others.
    #[must_use]
    pub fn from_parts_that_read(parts: Parts) -> Self {
        let (db, problems) = Self::build(parts);
        for problem in &problems {
            tracing::warn!(
                error = problem as &dyn std::error::Error,
                "navigation data left out"
            );
        }
        db
    }

    /// The archives of the charts whose cycles this database tells, the smallest first. A map
    /// that draws others would show what the crew is not told of.
    #[must_use]
    pub fn chart_files(&self) -> &[PathBuf] {
        &self.chart_files
    }

    /// The legs of a procedure as they are published, its courses made true.
    ///
    /// None where there is no such procedure or transition, or where the text file of the
    /// procedures is not installed.
    ///
    /// # Errors
    ///
    /// The first leg that is not readable, and why. A procedure without one of its legs
    /// would lead elsewhere than it is published.
    pub fn legs(
        &self,
        airport: &str,
        key: &str,
        transition: Option<&str>,
    ) -> Result<Vec<ProcedureLeg>, NavDataError> {
        let ident = self.airport_ident(airport);
        let Some(procedures) = &self.procedures else {
            return Ok(Vec::new());
        };
        let legs = procedures.published_legs(&ident, key, transition)?;
        let legs = legs.into_iter();
        Ok(legs.map(|leg| self.published_leg(&ident, leg)).collect())
    }

    fn published(&self) -> Option<&Published> {
        self.airports_have
            .directory
            .as_ref()
            .and_then(Directory::published)
    }

    /// The fix of a procedure or an airway, with all the database has on it.
    fn describe(&self, ident: &str, kind: PointKind, at: LatLon) -> NavPoint {
        match self.places.called_at(ident, at) {
            // The place stays the one the route is coded with.
            Some(place) => NavPoint {
                at,
                ..place.point.clone()
            },
            // The packs give a fix eight letters at most, and an identifier has room for sixteen.
            None => NavPoint::new(Ident::new(ident).unwrap_or_default(), kind, at),
        }
    }

    fn airway_point(&self, fix: &AirwayFix) -> NavPoint {
        self.describe(&fix.ident, PointKind::Fix, fix.at)
    }

    /// The fix of a leg of a procedure of `airport`.
    fn procedure_point(&self, airport: &str, ident: &str, kind: PointKind, at: LatLon) -> NavPoint {
        let mut point = self.describe(ident, kind, at);
        if kind == PointKind::Runway {
            point.elevation_ft = self.threshold_ft(airport, ident);
        }
        point
    }

    /// A leg as it is published, with its fix.
    fn published_leg(&self, airport: &str, published: PublishedLeg) -> ProcedureLeg {
        let PublishedLeg { leg, kind, .. } = published;
        let fix = leg.fix();
        let point = fix.map(|fix| self.procedure_point(airport, &fix.ident, kind, fix.at));
        ProcedureLeg { leg, point }
    }

    /// A procedure of `airport` as a row of its fixes, for when its legs are not known.
    fn row_of_fixes(
        &self,
        airport: &str,
        key: &str,
        transition: Option<&str>,
    ) -> Vec<ProcedureLeg> {
        let procedures = self.procedures.as_ref();
        let steps = procedures.map(|procedures| procedures.steps(airport, key, transition));
        let steps = steps.into_iter().flatten();
        steps.map(|step| self.straight_leg(airport, step)).collect()
    }

    /// The straight way to a fix.
    fn straight_leg(&self, airport: &str, step: Step) -> ProcedureLeg {
        let point = self.procedure_point(airport, &step.ident, step.kind, step.at);
        let mut to = ProcedureLeg::to(point, step.role);
        to.leg.altitude = step.limit;
        to
    }

    /// The height of the threshold of the runway a fix such as `RW27` stands on.
    fn threshold_ft(&self, airport: &str, fix: &str) -> Option<f64> {
        let runway = fix.strip_prefix("RW")?;
        let ends = &airports::by_code(&self.airports, airport)?.runways;
        ends.iter()
            .flat_map(|runway| &runway.ends)
            .find(|end| end.designator.as_str() == runway)
            .map(|end| f64::from(end.elevation_msl_m) * FEET_PER_METRE)
    }

    /// The code an airport goes by here, from any code it answers to.
    fn airport_ident(&self, code: &str) -> String {
        airports::by_code(&self.airports, code)
            .map_or_else(|| code.to_owned(), |record| record.ids.primary.to_string())
    }

    /// The nearest embedded airport, however far.
    fn nearest_record(&self, at: LatLon) -> Option<&flightbag_core::AirportRecord> {
        let nearest = self.places.nearest(PointKind::Airport, at, 1);
        airports::by_code(&self.airports, &nearest.first()?.ident)
    }

    /// The height of the ground, or as near to it as an airport can tell.
    fn ground_ft(&self, at: LatLon) -> f64 {
        self.terrain_ft(at)
            .or_else(|| Some(f64::from(self.nearest_record(at)?.elevation_msl_m) * FEET_PER_METRE))
            .unwrap_or_default()
    }
}

impl NavDb for Sim3xNavDb {
    fn editions(&self) -> Vec<Edition> {
        self.editions.clone()
    }

    fn missing(&self) -> Vec<Database> {
        self.missing.clone()
    }

    fn airport(&self, ident: &str) -> Option<Airport> {
        let ident = ident.trim().to_ascii_uppercase();
        let comms = self.comms.as_ref();
        let mut airport = if let Some(record) = airports::by_code(&self.airports, &ident) {
            airports::airport(record, comms)
        } else {
            let mut called = self.places.called(&ident);
            let place = called
                .find(|place| place.point.kind == PointKind::Airport)
                .or_else(|| self.landings.others().called(&ident).next())?;
            airports::unsurveyed(place, comms)
        };
        self.landings.complete(&mut airport);
        if let Some(published) = self.published() {
            published.complete(&mut airport);
        }
        airport.time_zone = self.zones.at(airport.point.at);
        Some(airport)
    }

    fn named(&self, ident: &str, near: LatLon) -> Vec<NavPoint> {
        let ident = ident.trim().to_ascii_uppercase();
        let mut found = self.places.named(&ident, near);
        found.extend(self.landings.others().named(&ident, near));
        found
    }

    fn starting_with(&self, prefix: &str, near: LatLon, limit: usize) -> Vec<NavPoint> {
        let prefix = prefix.trim().to_ascii_uppercase();
        self.places.starting_with(&prefix, near, limit)
    }

    fn searching(&self, text: &str, city: bool, near: LatLon, limit: usize) -> Vec<NavPoint> {
        self.places.searching(text, city, near, limit)
    }

    fn nearest(&self, kind: PointKind, near: LatLon, limit: usize) -> Vec<NavPoint> {
        self.places.nearest(kind, near, limit)
    }

    fn airports_within(&self, near: LatLon, radius_nm: f64) -> Vec<NavPoint> {
        self.places.around(PointKind::Airport, near, radius_nm)
    }

    fn landings_within(&self, near: LatLon, radius_nm: f64) -> Vec<NavPoint> {
        let measured = self.places.measured_outward(near, radius_nm);
        measured.map(|(_, point)| point.clone()).collect()
    }

    fn surface(&self, ident: &str) -> Surface {
        self.landings.surface(ident)
    }

    fn nearest_airports(
        &self,
        near: LatLon,
        criteria: &AirportCriteria,
        limit: usize,
    ) -> Vec<Airport> {
        let others = self.landings.others();
        let mut others = others.measured_outward(near, NEAREST_NM).peekable();
        let mut airports = self.places.measured_outward(near, NEAREST_NM).peekable();
        let points = std::iter::from_fn(|| {
            let other_nm = others.peek().map(|(distance, _)| *distance);
            let nearer = |(airport_nm, _): &_| other_nm.is_none_or(|other| *airport_nm <= other);
            airports.next_if(nearer).or_else(|| others.next())
        });
        let airports = points.filter_map(|(_, point)| self.airport(&point.ident));
        let admitted = airports.filter(|airport| airport.is_wanted_by(criteria));
        admitted.take(limit).collect()
    }

    fn within(&self, corners: [LatLon; 2], kinds: &[PointKind], limit: usize) -> Vec<NavPoint> {
        let [sw, ne] = corners;
        self.places.within(&Bounds::between(sw, ne), kinds, limit)
    }

    fn airport_marks(&self, corners: [LatLon; 2], limit: usize) -> Vec<AirportMark> {
        let points = self.within(corners, &[PointKind::Airport], limit);
        let mut marks: Vec<AirportMark> = points
            .iter()
            .filter_map(|point| {
                let airport = self.airport(&point.ident)?;
                let approaches = self.procedures.as_ref();
                let instrument = approaches.map(|all| all.has_approach(&point.ident));
                let mut mark = airport.mark(instrument);
                if mark.surface == Surface::Unknown && point.longest_runway_ft.is_some() {
                    mark.surface = self.landings.surface(&point.ident);
                }
                Some(mark)
            })
            .collect();
        let [sw, ne] = corners;
        let room = limit.saturating_sub(marks.len());
        marks.extend(self.landings.marks(&Bounds::between(sw, ne), room));
        marks
    }

    fn navaid_marks(&self, corners: [LatLon; 2], limit: usize) -> Vec<NavaidMark> {
        let [sw, ne] = corners;
        self.navaids.within(&Bounds::between(sw, ne), limit)
    }

    fn station(&self, point: &NavPoint) -> Option<StationFacts> {
        self.published()?.station(point)
    }

    fn localizer(&self, ident: &str, near: LatLon) -> Option<LatLon> {
        self.procedures.as_ref()?.localizer(ident, near)
    }

    fn has_directory(&self) -> bool {
        self.airports_have.directory.is_some()
    }

    fn directory(&self, ident: &str) -> Option<DirectoryEntry> {
        let ident = ident.trim().to_ascii_uppercase();
        self.airports_have.directory.as_ref()?.entry(&ident)
    }

    fn terminal_charts(&self, ident: &str) -> Vec<TerminalChart> {
        self.airports_have
            .terminal
            .of(&ident.to_ascii_uppercase())
            .to_vec()
    }

    fn airport_surface(&self, corners: [LatLon; 2]) -> Vec<SurfacePart> {
        let surfaces = self.airports_have.surfaces.as_ref();
        surfaces.map_or_else(Vec::new, |surfaces| surfaces.between_blocking(corners))
    }

    fn procedures(&self, ident: &str) -> Vec<ProcedureHead> {
        let ident = self.airport_ident(ident);
        self.procedures
            .as_ref()
            .map(|procedures| procedures.heads(&ident))
            .unwrap_or_default()
    }

    fn procedure(&self, ident: &str, key: &str, transition: Option<&str>) -> Vec<ProcedureLeg> {
        let published = self.legs(ident, key, transition).unwrap_or_else(|error| {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "a procedure is loaded as a row of its fixes"
            );
            Vec::new()
        });
        if published.is_empty() {
            return self.row_of_fixes(&self.airport_ident(ident), key, transition);
        }
        published
    }

    fn path_point(&self, ident: &str, key: &str) -> Option<PathPoint> {
        let procedures = self.procedures.as_ref()?;
        procedures.path_point(&self.airport_ident(ident), key)
    }

    fn satellite_channel(&self, ident: &str, key: &str) -> Option<SatelliteChannel> {
        let procedures = self.procedures.as_ref()?;
        procedures.satellite_channel(&self.airport_ident(ident), key)
    }

    fn airway_through(&self, route: &str, through: &str) -> Vec<NavPoint> {
        let fixes = self.airways.through(route, through);
        fixes.iter().map(|fix| self.airway_point(fix)).collect()
    }

    fn airway_legs(
        &self,
        near: LatLon,
        radius_nm: f64,
        level: AirwayLevel,
        limit: usize,
    ) -> Vec<AirwayLeg> {
        let legs = self.airways.legs_near(near, radius_nm, level, limit);
        legs.into_iter()
            .map(|leg| AirwayLeg {
                level,
                ends: leg.ends.each_ref().map(|fix| self.airway_point(fix)),
                minimum_ft: leg.ends.first().and_then(|from| from.minimum_ft),
                route: leg.route,
            })
            .collect()
    }

    fn airway(&self, route: &str, from: &str, to: &str) -> Vec<NavPoint> {
        let fixes = self.airways.between(route, from, to);
        fixes.iter().map(|fix| self.airway_point(fix)).collect()
    }

    fn airspaces(&self, near: LatLon, radius_nm: f64) -> Vec<Airspace> {
        self.airspaces
            .near(near, radius_nm, |at| self.ground_ft(at))
    }

    fn airspace_frequencies(&self, space: &Airspace) -> Vec<AirportFrequency> {
        self.airspaces.frequencies(space)
    }

    fn obstacles(&self, near: LatLon, radius_nm: f64) -> Vec<Obstacle> {
        self.obstacles.near(near, radius_nm)
    }

    fn terrain_ft(&self, at: LatLon) -> Option<f64> {
        let height_ft = self.terrain.as_ref()?.height_msl_ft(at)?;
        is_ground(height_ft).then_some(height_ft)
    }

    fn grid_altitude_ft(&self, corner: [i16; 2]) -> Option<f64> {
        self.off_route.of(corner)
    }

    fn variation_deg(&self, at: LatLon) -> f64 {
        let position = GeodeticPosition::wgs84(at.lat_deg, at.lon_deg, 0.0);
        match world_geomag::wmm2025(position, self.year) {
            Ok(field) => field.declination_deg,
            Err(error) => {
                tracing::debug!(%error, at.lat_deg, at.lon_deg, "no magnetic field");
                self.nearest_record(at)
                    .map_or(0.0, |record| f64::from(record.mag_var_deg))
            }
        }
    }
}
