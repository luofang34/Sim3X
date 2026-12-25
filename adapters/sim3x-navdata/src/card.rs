//! Databases as the files of a folder, such as the unit's memory card: which there are, what
//! each says of itself, and whether one is whole.

#[cfg(test)]
mod real_set;
#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flightbag_core::{AirportDatabase, SimWptIndex};
use sim3x_avionics::navdata::{Edition, Holds};
use sim3x_avionics::suite::updates::{Issue, Offered};

use crate::airspace::{self, Airspaces};
use crate::archive::{Archive, Damage, OnDisk};
use crate::database::read_procedures;
use crate::directory::Directory;
use crate::editions::{self, coverage};
use crate::error::NavDataError;
use crate::obstacles::Obstacles;
use crate::parts::{self, cycle_beside, first, read};
use crate::procedures::ServiceLevels;
use crate::sums;
use crate::surface::AirportSurfaces;
use crate::terminal::TerminalCharts;

/// Where a pack of procedures has its cycle, bytes.
const PROCEDURES_CYCLE: std::ops::Range<usize> = 12..16;
/// How far into a file its beginning is read to learn what it is, bytes.
const HEAD: u64 = 256;

/// What a file can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Airports,
    Waypoints,
    Procedures,
    Airspace,
    Areas,
    Directory,
    Taxiways,
    TerminalCharts,
    Obstacles,
    /// Charts that a display's map engine draws.
    Drawn,
}

/// A database that is a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseFile {
    name: &'static str,
    coverage: &'static str,
    holds: Holds,
    kind: Kind,
}

const fn file(
    name: &'static str,
    coverage: &'static str,
    holds: Holds,
    kind: Kind,
) -> DatabaseFile {
    DatabaseFile {
        name,
        coverage,
        holds,
        kind,
    }
}

/// Every database there can be, in the order the crew sees them.
const ALL: [DatabaseFile; 12] = {
    let [sectional, low, high] = parts::DRAWN;
    [
        file(
            parts::AIRPORTS,
            coverage::AIRPORTS,
            Holds::Navigation,
            Kind::Airports,
        ),
        file(
            parts::WAYPOINTS,
            coverage::WAYPOINTS,
            Holds::Navigation,
            Kind::Waypoints,
        ),
        file(
            parts::PROCEDURES,
            coverage::PROCEDURES,
            Holds::Navigation,
            Kind::Procedures,
        ),
        file(
            parts::AIRSPACE,
            coverage::AIRSPACE,
            Holds::Navigation,
            Kind::Airspace,
        ),
        file(
            parts::AIRSPACE_AREAS,
            coverage::AREAS,
            Holds::Navigation,
            Kind::Areas,
        ),
        file(
            parts::TERMINAL_CHARTS,
            coverage::TERMINAL_CHARTS,
            Holds::TerminalCharts,
            Kind::TerminalCharts,
        ),
        file(
            parts::AIRPORT_SURFACE,
            coverage::TAXIWAYS,
            Holds::Taxiways,
            Kind::Taxiways,
        ),
        file(
            parts::OBSTACLES,
            coverage::OBSTACLES,
            Holds::Obstacles,
            Kind::Obstacles,
        ),
        file(
            parts::AIRPORT_DIRECTORY,
            coverage::DIRECTORY,
            Holds::Directory,
            Kind::Directory,
        ),
        file(sectional.1, sectional.0, Holds::Charts, Kind::Drawn),
        file(low.1, low.0, Holds::Charts, Kind::Drawn),
        file(high.1, high.0, Holds::Charts, Kind::Drawn),
    ]
};

impl DatabaseFile {
    /// The database whose file is called `name`.
    #[must_use]
    pub fn called(name: &str) -> Option<Self> {
        ALL.into_iter().find(|database| database.name == name)
    }

    /// The databases in `folder` beside those this computer flies with, which are taken from
    /// the first of `aboard` that has them.
    #[must_use]
    pub fn offered_blocking(folder: &Path, aboard: &[PathBuf]) -> Vec<Offered> {
        let there = ALL
            .into_iter()
            .filter(|database| folder.join(database.name).is_file());
        there
            .map(|database| Offered {
                file: database.name.to_owned(),
                coverage: database.coverage.to_owned(),
                holds: database.holds,
                on_card: database.issue_blocking(folder),
                aboard: database.aboard_blocking(aboard),
            })
            .collect()
    }

    /// The files in `folder` that make up this database, and their names. The database itself
    /// comes first.
    ///
    /// A pack of waypoints does not say which cycle it is of, and the areas and the directory
    /// say only their day: the manifest beside them tells the cycle.
    /// The text that says which approaches have vertical guidance is of use only beside the
    /// procedures of its own cycle. Every file brings the sum that stands beside it.
    #[must_use]
    pub fn files_blocking(self, folder: &Path) -> Vec<(PathBuf, String)> {
        let names = self.names_blocking(folder);
        let files = names.iter().flat_map(|name| {
            let file = (folder.join(name), (*name).to_owned());
            std::iter::once(file).chain(sums::beside(folder, name))
        });
        files.collect()
    }

    fn names_blocking(self, folder: &Path) -> Vec<&'static str> {
        let mut names = vec![self.name];
        match self.kind {
            Kind::Waypoints | Kind::Areas | Kind::Directory => {
                let manifests = parts::MANIFESTS.into_iter();
                names.extend(manifests.filter(|name| folder.join(name).is_file()));
            }
            Kind::Procedures => {
                let levels = folder.join(parts::SERVICE_LEVELS);
                if self.has_levels_blocking(folder, &levels) {
                    names.push(parts::SERVICE_LEVELS);
                }
            }
            _ => {}
        }
        names
    }

    fn has_levels_blocking(self, folder: &Path, levels: &Path) -> bool {
        let Ok(head) = head_blocking(levels) else {
            return false;
        };
        let procedures = self.edition_blocking(folder);
        let same = procedures.is_ok_and(|edition| edition.cycle == ServiceLevels::cycle_of(&head));
        if !same {
            tracing::warn!(
                path = %levels.display(),
                "it is of another cycle than the procedures beside it"
            );
        }
        same
    }

    fn issue_blocking(self, folder: &Path) -> Option<Issue> {
        let edition = self.edition_blocking(folder);
        let edition = edition.inspect_err(|error| {
            let error = error as &dyn std::error::Error;
            tracing::warn!(error, name = self.name, "a database cannot be used");
        });
        let size = std::fs::metadata(folder.join(self.name)).ok()?.len();
        edition.ok().map(|edition| Issue {
            edition,
            bytes: size,
        })
    }

    /// The one this computer has. The program has airports of its own, which count as long as
    /// no newer ones are there.
    fn aboard_blocking(self, directories: &[PathBuf]) -> Option<Issue> {
        let file = first(directories, self.name);
        let file = file.and_then(|path| self.issue_blocking(path.parent()?));
        let embedded = (self.kind == Kind::Airports).then(sim_scenery::builtin_airport_database);
        let embedded = embedded.and_then(|airports| editions::of_airports(airports));
        let embedded = embedded.map(|edition| Issue { edition, bytes: 0 });
        let issues = [embedded, file].into_iter().flatten();
        issues.max_by_key(|issue| issue.edition.effective_utc_s)
    }

    /// Which edition the database in `folder` says it is, by reading no more of it than that
    /// takes: a file cut short further on may still say so.
    fn edition_blocking(self, folder: &Path) -> Result<Edition, NavDataError> {
        let path = folder.join(self.name);
        let edition = match self.kind {
            Kind::Airports => {
                let airports = read_airports(&path)?;
                airports_edition(&airports)?
            }
            Kind::Waypoints => {
                let head = head_blocking(&path)?;
                if !head.starts_with(b"SIMWPT0") {
                    let bytes = head.len();
                    return Err(NavDataError::Waypoints { bytes });
                }
                editions::of_cycle(self.coverage, &cycle_beside(&path).unwrap_or_default())
            }
            Kind::Procedures => {
                let head = head_blocking(&path)?;
                let cycle = head
                    .get(PROCEDURES_CYCLE)
                    .filter(|_| head.starts_with(b"FBCIFP01"))
                    .and_then(|cycle| std::str::from_utf8(cycle).ok());
                let bytes = head.len();
                let cycle = cycle.ok_or(NavDataError::Procedures { bytes })?;
                editions::of_cycle(self.coverage, cycle)
            }
            Kind::Areas => {
                let effective = airspace::areas_effective(&read(&path)?)?;
                airspace::areas_edition(&effective, cycle_beside(&path).as_deref())
            }
            Kind::Directory => {
                let directory = Directory::read(read(&path)?)?;
                directory.edition(cycle_beside(&path).as_deref())
            }
            Kind::Obstacles => Obstacles::edition_of(&head_blocking(&path)?),
            Kind::Airspace | Kind::Taxiways | Kind::TerminalCharts | Kind::Drawn => {
                let archive = Archive::open_blocking(OnDisk::at(&path));
                let cycle = archive.and_then(|archive| archive.cycle_blocking());
                editions::of_cycle(
                    self.coverage,
                    &cycle.map_err(|detail| self.damaged(detail))?,
                )
            }
        };
        Ok(edition.holding(self.holds))
    }

    fn damaged(self, detail: Damage) -> NavDataError {
        match self.kind {
            Kind::Airspace => NavDataError::Airspace { detail },
            Kind::Taxiways => NavDataError::AirportSurface { detail },
            Kind::TerminalCharts => NavDataError::TerminalCharts { detail },
            _ => NavDataError::Charts {
                coverage: self.coverage,
                detail,
            },
        }
    }

    /// Reads the database in `folder` as a whole, as the display will.
    ///
    /// # Errors
    ///
    /// When it is damaged or cut short, or is not what the sum beside it is of. Obstacles come
    /// as lines of text without their number: a file of them that is cut off at the end of a
    /// line is refused only where it has a sum.
    pub fn check_blocking(self, folder: &Path) -> Result<Edition, NavDataError> {
        for name in self.names_blocking(folder) {
            sums::check_blocking(folder, name)?;
        }
        let edition = self.read_blocking(folder)?;
        let levels = folder.join(parts::SERVICE_LEVELS);
        if self.kind == Kind::Procedures && levels.is_file() {
            let levels = ServiceLevels::read_whole(&read(&levels)?)?;
            levels.of_cycle(&edition.cycle)?;
        }
        Ok(edition)
    }

    /// Reads the file of this database in `folder` as a whole.
    fn read_blocking(self, folder: &Path) -> Result<Edition, NavDataError> {
        let path = folder.join(self.name);
        match self.kind {
            Kind::Airports | Kind::Areas | Kind::Directory => {}
            Kind::Waypoints => check_waypoints(&read(&path)?)?,
            Kind::Procedures => read_procedures(read(&path)?).map(|_| ())?,
            Kind::Obstacles => Obstacles::read_whole(&read(&path)?).map(|_| ())?,
            Kind::Airspace | Kind::Taxiways | Kind::TerminalCharts | Kind::Drawn => {
                let whole = Archive::open_blocking(OnDisk::at(&path))
                    .and_then(|archive| archive.check_blocking());
                whole.map_err(|detail| self.damaged(detail))?;
                match self.kind {
                    Kind::Airspace => Airspaces::read(&read(&path)?).map(|_| ())?,
                    Kind::Taxiways => AirportSurfaces::open_blocking(&path).map(|_| ())?,
                    Kind::TerminalCharts => TerminalCharts::open_blocking(&path).map(|_| ())?,
                    _ => {}
                }
            }
        }
        self.edition_blocking(folder)
    }
}

/// Refuses the file called `name` in `folder` when it is damaged or cut short, or is not what
/// the sum beside it is of. What else lies in the folder is not looked at.
pub(crate) fn whole_blocking(folder: &Path, name: &str) -> Result<(), NavDataError> {
    sums::check_blocking(folder, name)?;
    match DatabaseFile::called(name) {
        Some(database) => database.read_blocking(folder).map(|_| ()),
        None if name == parts::SERVICE_LEVELS => {
            ServiceLevels::read_whole(&read(&folder.join(name))?).map(|_| ())
        }
        None => Ok(()),
    }
}

/// The airports of the pack at `path`, which has a checksum over all of it.
pub(crate) fn read_airports(path: &Path) -> Result<Arc<AirportDatabase>, NavDataError> {
    let read = sim_scenery::airport_database_from_pack_file(path);
    read.map(Arc::new).map_err(|error| NavDataError::Airports {
        detail: error.to_string(),
    })
}

fn airports_edition(airports: &AirportDatabase) -> Result<Edition, NavDataError> {
    let edition = editions::of_airports(airports);
    edition.ok_or_else(|| NavDataError::Airports {
        detail: "it has no airports".to_owned(),
    })
}

/// Refuses a pack of waypoints that is cut short, which would be read without the names or the
/// radio sites that are missing.
fn check_waypoints(bytes: &[u8]) -> Result<(), NavDataError> {
    let pack = SimWptIndex::from_bytes(bytes);
    let whole = pack.zip(end_of_names(bytes)).is_some_and(|(pack, end)| {
        // What follows the names are the radio sites.
        bytes.len() == end || (bytes.len() > end && pack.comms().is_some())
    });
    let bytes = bytes.len();
    whole.then_some(()).ok_or(NavDataError::Waypoints { bytes })
}

/// Where the names of the waypoints end, which follow the table of them.
fn end_of_names(pack: &[u8]) -> Option<usize> {
    /// Bytes before the table, and those of a waypoint in it by the version of the pack.
    const TABLE: usize = 16;
    const LONG: [usize; 2] = [24, 32];
    let number = |bytes: &[u8], at: usize| {
        let bytes = bytes.get(at..)?.first_chunk::<4>()?;
        usize::try_from(u32::from_le_bytes(*bytes)).ok()
    };
    let long = *LONG.get(number(pack, 8)?.checked_sub(1)?)?;
    let table = number(pack, 12)?.checked_mul(long)?;
    let names = TABLE.checked_add(table)?;
    let ends = pack.get(TABLE..names)?.chunks_exact(long).map(|waypoint| {
        let length = waypoint.get(9).copied().map_or(0, usize::from);
        number(waypoint, 20).unwrap_or(0).saturating_add(length)
    });
    names.checked_add(ends.max().unwrap_or(0))
}

/// The beginning of the file at `path`.
fn head_blocking(path: &Path) -> Result<Vec<u8>, NavDataError> {
    let failed = |source| NavDataError::Read {
        path: path.to_owned(),
        source,
    };
    let file = File::open(path).map_err(failed)?;
    let mut head = Vec::new();
    file.take(HEAD).read_to_end(&mut head).map_err(failed)?;
    Ok(head)
}
