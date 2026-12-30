//! What can be wrong with the data a database is built from.

use std::path::PathBuf;

use avionics_navpacks::ProcedureError;

/// Data that cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum NavDataError {
    /// A file could not be read.
    #[error("reading {path} failed")]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: std::io::Error,
    },
    /// A folder has no manifest, so nobody knows which cycle it is.
    #[error("the folder has no manifest")]
    NoManifest,
    /// A manifest is damaged, or says nothing of the time.
    #[error("the manifest {} is not readable", path.display())]
    Manifest {
        /// The file.
        path: PathBuf,
        /// What was wrong, and where.
        #[source]
        source: serde_json::Error,
    },
    /// A manifest does not say a time that begins and ends.
    #[error("the manifest {} is of the time from {from:?} until {until:?}", path.display())]
    Window {
        /// The file.
        path: PathBuf,
        /// When it begins, as it is written.
        from: String,
        /// When it ends, as it is written.
        until: String,
    },
    /// The airport pack is damaged.
    #[error("the airport pack is not readable: {detail}")]
    Airports {
        /// What was wrong.
        detail: String,
    },
    /// The waypoint pack is not one, or is cut short.
    #[error("the waypoint pack of {bytes} bytes is not a readable SIMWPT pack")]
    Waypoints {
        /// Its size.
        bytes: usize,
    },
    /// The procedure pack is not one, or is cut short.
    #[error("the procedure pack of {bytes} bytes is not a readable FBCIFP01 pack")]
    Procedures {
        /// Its size.
        bytes: usize,
    },
    /// The airspace archive is damaged.
    #[error("the airspace archive is not readable: {detail}")]
    Airspace {
        /// What was wrong, and where.
        detail: String,
    },
    /// The directory of airports is damaged.
    #[error("the directory of airports is not readable: {detail}")]
    AirportDirectory {
        /// What was wrong, and where.
        detail: String,
    },
    /// The archive of airport surfaces is damaged.
    #[error("the archive of airport surfaces is not readable: {detail}")]
    AirportSurface {
        /// What was wrong, and where.
        detail: String,
    },
    /// The archive of terminal charts has no readable list of them.
    #[error("the archive of terminal charts is not readable: {detail}")]
    TerminalCharts {
        /// What was wrong, and where.
        detail: String,
    },
    /// An archive of charts is damaged.
    #[error("the archive of {coverage} is not readable: {detail}")]
    Charts {
        /// Which charts.
        coverage: &'static str,
        /// What was wrong, and where.
        detail: String,
    },
    /// A file does not have all it says it has.
    #[error("the file of {coverage} is cut short")]
    CutShort {
        /// What it covers.
        coverage: &'static str,
    },
    /// A file is not the one that the sum beside it is of.
    #[error("{} is not the file that the sum beside it is of", path.display())]
    Sum {
        /// The file.
        path: PathBuf,
    },
    /// The obstacle file holds no obstacle.
    #[error("none of the {lines} lines of the obstacle file is an obstacle record")]
    Obstacles {
        /// Lines it has.
        lines: usize,
    },
    /// The text file of the procedures, or one of its legs, cannot be used.
    #[error(transparent)]
    ProcedureText(#[from] ProcedureError),
    /// The text file is of another cycle than the procedures. An approach may have lost its
    /// glidepath since.
    #[error("the text file of the procedures is of cycle {text:?} but they are of {procedures:?}")]
    ProcedureTextCycle {
        /// The cycle of the text file.
        text: String,
        /// The cycle of the procedures.
        procedures: String,
    },
}
