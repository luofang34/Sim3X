//! What a database is built from, and where a host's files are found.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use flightbag_core::AirportDatabase;
use sim3x_avionics::navdata::NavDb;

use crate::card::{read_airports, whole_blocking};
use crate::editions;
use crate::error::NavDataError;
use crate::terrain::TerrainHeights;

/// The names the packs have in a directory of compiled data.
pub(crate) const AIRPORTS: &str = "global_airports.bin";
pub(crate) const WAYPOINTS: &str = "nasr_waypoints.bin";
pub(crate) const PROCEDURES: &str = "cifp_procedures.bin";
pub(crate) const AIRSPACE: &str = "airspace.pmtiles";
pub(crate) const AIRSPACE_AREAS: &str = "airspace_areas.json";
pub(crate) const AIRPORT_SURFACE: &str = "airport_surface.pmtiles";
pub(crate) const AIRPORT_DIRECTORY: &str = "airport_directory.bin";
pub(crate) const TERMINAL_CHARTS: &str = "terminal_charts.pmtiles";
/// What a display's map engine draws besides, and what each is called.
pub(crate) const DRAWN: [(&str, &str); 3] = [
    ("Sectional Charts", "vfr_sectional.pmtiles"),
    ("Low Enroute Charts", "ifr_low.pmtiles"),
    ("High Enroute Charts", "ifr_high.pmtiles"),
];
/// The names the FAA gives its text files.
pub(crate) const SERVICE_LEVELS: &str = "FAACIFP18";
pub(crate) const OBSTACLES: &str = "DOF.DAT";
/// Say which cycle the packs beside them are of.
pub(crate) const MANIFESTS: [&str; 2] = ["flightbag_nasr_manifest.json", "manifest.json"];

/// The data of a database. Every part but the airports can be missing.
#[derive(Clone)]
pub struct Parts {
    /// Airports, runways and frequencies: a `SIMAPT01` pack. The default is the one embedded
    /// in the program.
    pub airports: Arc<AirportDatabase>,
    /// Navaids, fixes, visual points and radio sites: a `SIMWPT01` or `SIMWPT02` pack.
    pub waypoints: Option<Vec<u8>>,
    /// The cycle of the waypoint pack, `2611`, which the pack itself does not say.
    pub waypoint_cycle: Option<String>,
    /// Procedures and airways: an `FBCIFP01` pack.
    pub procedures: Option<Vec<u8>>,
    /// The ARINC 424 text the procedure pack was compiled from, `FAACIFP18`. Only it says
    /// which satellite approaches are published as LPV or LNAV/VNAV, and what is flown
    /// between the fixes of a procedure, for which it must be of the pack's own cycle; and it
    /// has the off-route altitudes of the squares of one degree.
    pub service_levels: Option<Vec<u8>>,
    /// Airspace: a compiled PMTiles archive.
    pub airspace: Option<Vec<u8>>,
    /// The airspace such an archive does not have: radar service areas, veils and
    /// identification zones.
    pub airspace_areas: Option<Vec<u8>>,
    /// The cycle those areas were issued for, which say only their day.
    pub area_cycle: Option<String>,
    /// The compiled directory of airports.
    pub airport_directory: Option<Vec<u8>>,
    /// The cycle the directory was issued for, which says only its day.
    pub directory_cycle: Option<String>,
    /// Where the archive of taxiways, hot spots and hold lines is. It is too large to hold
    /// in memory: a few tiles are read where a map looks at an airport.
    pub airport_surface: Option<PathBuf>,
    /// Where the archive of terminal charts is, of which only the list is read here.
    pub terminal_charts: Option<PathBuf>,
    /// The archives of the other charts, by what they are called. A display's map engine
    /// draws them; of each only its cycle is read here.
    pub drawn_charts: Vec<(String, PathBuf)>,
    /// Obstacles: the text of the FAA Digital Obstacle File, `DOF.DAT`.
    pub obstacles: Option<Vec<u8>>,
    /// Terrain heights.
    pub terrain: Option<Arc<dyn TerrainHeights>>,
    /// The date magnetic variation is worked out for, seconds from 1970. The default is the
    /// first day of the airports' cycle.
    pub date_unix_s: Option<i64>,
}

impl Default for Parts {
    fn default() -> Self {
        Self {
            airports: Arc::clone(sim_scenery::builtin_airport_database()),
            waypoints: None,
            waypoint_cycle: None,
            procedures: None,
            service_levels: None,
            airspace: None,
            airspace_areas: None,
            area_cycle: None,
            airport_directory: None,
            directory_cycle: None,
            airport_surface: None,
            terminal_charts: None,
            drawn_charts: Vec::new(),
            obstacles: None,
            terrain: None,
            date_unix_s: None,
        }
    }
}

impl std::fmt::Debug for Parts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let size = |part: &Option<Vec<u8>>| part.as_ref().map(Vec::len);
        f.debug_struct("Parts")
            .field("airports", &self.airports.len())
            .field("waypoint_bytes", &size(&self.waypoints))
            .field("waypoint_cycle", &self.waypoint_cycle)
            .field("procedure_bytes", &size(&self.procedures))
            .field("service_level_bytes", &size(&self.service_levels))
            .field("airspace_bytes", &size(&self.airspace))
            .field("airspace_area_bytes", &size(&self.airspace_areas))
            .field("area_cycle", &self.area_cycle)
            .field("directory_bytes", &size(&self.airport_directory))
            .field("directory_cycle", &self.directory_cycle)
            .field("airport_surface", &self.airport_surface)
            .field("terminal_charts", &self.terminal_charts)
            .field("drawn_charts", &self.drawn_charts)
            .field("obstacle_bytes", &size(&self.obstacles))
            .field("terrain", &self.terrain.is_some())
            .field("date_unix_s", &self.date_unix_s)
            .finish()
    }
}

impl Parts {
    /// Finds the parts in `directories`: each is taken from the first directory that has it, or
    /// from another one where its authority corrected the same cycle later. A correction that is
    /// damaged does not take the place of a sound edition. A file that is missing or unreadable
    /// is logged and left out. The clock of this computer says which airports are in force; see
    /// [`find_on`](Self::find_on).
    #[must_use]
    pub fn find(directories: &[PathBuf]) -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        Self::find_on(
            directories,
            now.map_or(0, |since| since.as_secs().cast_signed()),
        )
    }

    /// Finds the parts for a flight at `utc_s`, in seconds from 1970. The airports are those
    /// of a file or those of the program, whichever are the newer of the ones in force then.
    #[must_use]
    pub fn find_on(directories: &[PathBuf], utc_s: i64) -> Self {
        let (waypoints, waypoint_cycle) = with_cycle(take(directories, WAYPOINTS));
        let (airspace_areas, area_cycle) = with_cycle(take(directories, AIRSPACE_AREAS));
        let (airport_directory, directory_cycle) = with_cycle(take(directories, AIRPORT_DIRECTORY));
        Self {
            airports: airports(directories, utc_s),
            waypoints,
            waypoint_cycle,
            procedures: take(directories, PROCEDURES).map(|(_, bytes)| bytes),
            service_levels: take(directories, SERVICE_LEVELS).map(|(_, bytes)| bytes),
            airspace: take(directories, AIRSPACE).map(|(_, bytes)| bytes),
            airspace_areas,
            area_cycle,
            airport_directory,
            directory_cycle,
            airport_surface: first(directories, AIRPORT_SURFACE),
            terminal_charts: first(directories, TERMINAL_CHARTS),
            drawn_charts: DRAWN
                .into_iter()
                .filter_map(|(called, file)| Some((called.to_owned(), first(directories, file)?)))
                .collect(),
            obstacles: take(directories, OBSTACLES).map(|(_, bytes)| bytes),
            terrain: None,
            date_unix_s: None,
        }
    }

    /// Whether a flight at `utc_s`, in seconds from 1970, has other airports from
    /// `directories` than `in_use` has: with a cycle that begins, those of a file and those of
    /// the program take turns.
    #[must_use]
    pub fn has_other_airports(directories: &[PathBuf], utc_s: i64, in_use: &dyn NavDb) -> bool {
        let then = editions::of_airports(&airports(directories, utc_s));
        then.is_some_and(|then| !in_use.editions().contains(&then))
    }

    /// The names of the files [`find`](Self::find) looks for, the manifests included, but
    /// not those of [`large_file_names`](Self::large_file_names).
    #[must_use]
    pub fn file_names() -> Vec<String> {
        let packs = [
            AIRPORTS,
            WAYPOINTS,
            PROCEDURES,
            SERVICE_LEVELS,
            AIRSPACE,
            AIRSPACE_AREAS,
            AIRPORT_DIRECTORY,
        ];
        let names = packs.into_iter().chain(MANIFESTS);
        names.map(str::to_owned).collect()
    }

    /// The names of the files [`find`](Self::find) looks for that take long to copy to
    /// another device, which is of use without them meanwhile.
    #[must_use]
    pub fn large_file_names() -> Vec<String> {
        [AIRPORT_SURFACE, OBSTACLES].map(str::to_owned).to_vec()
    }

    /// The files [`find`](Self::find) would read in `directories`: gathered in one
    /// directory of another device, they make the same parts there.
    ///
    /// The archive of terminal charts is not among them: it goes with the other charts a
    /// display's map engine draws, and a list of charts that cannot be drawn is of no use.
    #[must_use]
    pub fn files(directories: &[PathBuf]) -> Vec<PathBuf> {
        let packs = [
            AIRPORTS,
            WAYPOINTS,
            PROCEDURES,
            SERVICE_LEVELS,
            AIRSPACE,
            AIRSPACE_AREAS,
            OBSTACLES,
            AIRPORT_DIRECTORY,
            AIRPORT_SURFACE,
        ];
        let found = packs
            .into_iter()
            .filter_map(|name| first(directories, name));
        let mut files: Vec<PathBuf> = found.collect();
        // One directory holds one set of manifests. That beside the waypoints counts most, for
        // the areas and the directory say at least their day.
        let need = [WAYPOINTS, AIRSPACE_AREAS, AIRPORT_DIRECTORY].into_iter();
        let mut manifests = need.filter_map(|name| {
            let pack = first(directories, name)?;
            let beside = MANIFESTS.map(|name| pack.with_file_name(name));
            let there: Vec<_> = beside.into_iter().filter(|path| path.is_file()).collect();
            (!there.is_empty()).then_some(there)
        });
        files.extend(manifests.next().into_iter().flatten());
        files
    }

    /// These parts with the obstacle file at `path`.
    ///
    /// # Errors
    ///
    /// The file cannot be read.
    pub fn with_obstacle_file(self, path: &Path) -> Result<Self, NavDataError> {
        Ok(Self {
            obstacles: Some(read(path)?),
            ..self
        })
    }

    /// These parts with a source of terrain heights.
    #[must_use]
    pub fn with_terrain(self, terrain: impl TerrainHeights + 'static) -> Self {
        Self {
            terrain: Some(Arc::new(terrain)),
            ..self
        }
    }
}

/// The airports of the first directory that has a pack of them, or those embedded in the
/// program. A pack that is damaged is logged.
fn airports(directories: &[PathBuf], utc_s: i64) -> Arc<AirportDatabase> {
    let embedded = Parts::default().airports;
    let Some(path) = first(directories, AIRPORTS) else {
        return embedded;
    };
    match read_airports(&path) {
        Ok(read) => in_force([read, embedded], utc_s),
        Err(error) => {
            tracing::warn!(error = &error as &dyn std::error::Error, "navigation data");
            embedded
        }
    }
}

/// The newer of two packs of airports, or the other as long as the cycle of the newer has not
/// begun. `now` is in seconds from 1970.
pub(crate) fn in_force(
    [file, embedded]: [Arc<AirportDatabase>; 2],
    now: i64,
) -> Arc<AirportDatabase> {
    let began = |airports: &AirportDatabase| {
        let began = editions::of_airports(airports)?.effective_utc_s;
        began.filter(|began| *began <= now)
    };
    if began(&file) >= began(&embedded) {
        file
    } else {
        embedded
    }
}

/// Everything in the file at `path`.
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, NavDataError> {
    std::fs::read(path).map_err(|source| NavDataError::Read {
        path: path.to_owned(),
        source,
    })
}

/// Where the file called `name` is that counts.
pub(crate) fn first(directories: &[PathBuf], name: &str) -> Option<PathBuf> {
    all(directories, name).into_iter().next()
}

/// Where the files called `name` are, the one that counts first: that of the first directory,
/// or of its cycle the one its authority corrected last. A cycle is published again when it was
/// wrong, and the wrong one can still lie in a directory that is searched earlier.
fn all(directories: &[PathBuf], name: &str) -> Vec<PathBuf> {
    let paths = directories.iter().map(|directory| directory.join(name));
    let files: Vec<PathBuf> = paths.filter(|path| path.is_file()).collect();
    let [leading, _, ..] = files.as_slice() else {
        return files;
    };
    let Some(published) = published_beside(leading) else {
        return files;
    };
    let is_edition = |path: &PathBuf| published_beside(path).as_ref() == Some(&published);
    let (editions, others): (Vec<_>, Vec<_>) = files.into_iter().partition(is_edition);
    corrected_first_blocking(editions, name)
        .into_iter()
        .chain(others)
        .collect()
}

/// The files called `name` of one cycle, the last correction that is whole first.
///
/// Reading a file as a whole takes time. So one is read only where it would take the place of
/// an earlier edition, and the earliest, which has none behind it, never.
fn corrected_first_blocking(files: Vec<PathBuf>, name: &str) -> Vec<PathBuf> {
    let numbered = files.into_iter().map(|path| {
        let number = path.parent().map_or(0, correction_in);
        (number, path)
    });
    let mut editions: Vec<(u64, PathBuf)> = numbered.collect();
    editions.sort_by_key(|(number, _)| Reverse(*number));
    let earliest = editions.last().map_or(0, |(number, _)| *number);
    let is_damaged = |(number, path): &&(u64, PathBuf)| {
        let folder = path.parent().filter(|_| *number > earliest);
        let Some(Err(error)) = folder.map(|folder| whole_blocking(folder, name)) else {
            return false;
        };
        let error = &error as &dyn std::error::Error;
        tracing::warn!(path = %path.display(), error, "a damaged correction is not used");
        true
    };
    let damaged = editions.iter().take_while(is_damaged).count();
    let sound = editions.into_iter().skip(damaged);
    sound.map(|(_, path)| path).collect()
}

/// The first readable file called `name`, with where it was.
fn take(directories: &[PathBuf], name: &str) -> Option<(PathBuf, Vec<u8>)> {
    for path in all(directories, name) {
        match read(&path) {
            Ok(bytes) => {
                tracing::info!(path = %path.display(), bytes = bytes.len(), "navigation data");
                return Some((path, bytes));
            }
            Err(error) => {
                tracing::warn!(error = &error as &dyn std::error::Error, "navigation data");
            }
        }
    }
    tracing::warn!(name, ?directories, "navigation data not found");
    None
}

/// What was read of a file, and the cycle the manifest beside it names.
fn with_cycle(taken: Option<(PathBuf, Vec<u8>)>) -> (Option<Vec<u8>>, Option<String>) {
    let cycle = taken.as_ref().and_then(|(path, _)| cycle_beside(path));
    (taken.map(|(_, bytes)| bytes), cycle)
}

/// Whose data it is and of which cycle. A correction shares both with the edition it corrects:
/// the authorities of two countries name their cycles alike.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Published {
    /// The authority, `faa_nasr`, where the manifest names one.
    pub(crate) authority: Option<String>,
    /// The cycle, `2613`.
    cycle: String,
}

/// What the manifest in `directory` says it is of.
pub(crate) fn published_in(directory: &Path) -> Option<Published> {
    manifests_in(directory).find_map(|manifest| {
        let authority = manifest.pointer("/upstream_nasr/authority");
        let authority = authority.or_else(|| manifest.get("authority"));
        Some(Published {
            authority: authority.and_then(|it| it.as_str()).map(str::to_owned),
            cycle: manifest.get("airac_code")?.as_str()?.to_owned(),
        })
    })
}

fn published_beside(pack: &Path) -> Option<Published> {
    published_in(pack.parent()?)
}

/// The cycle the manifest in the directory of `pack` names.
pub(crate) fn cycle_beside(pack: &Path) -> Option<String> {
    published_beside(pack).map(|published| published.cycle)
}

/// How often the cycle in `directory` was corrected after it was published, as its manifest
/// says. One that says nothing is the first edition.
pub(crate) fn correction_in(directory: &Path) -> u64 {
    let numbers = manifests_in(directory)
        .filter_map(|manifest| manifest.get("correction")?.get("number")?.as_u64());
    numbers.max().unwrap_or(0)
}

/// What the readable manifests in `directory` say.
fn manifests_in(directory: &Path) -> impl Iterator<Item = serde_json::Value> {
    MANIFESTS.iter().filter_map(|name| {
        let text = std::fs::read(directory.join(name)).ok()?;
        serde_json::from_slice(&text).ok()
    })
}
