//! What the avionics ask of a navigation database, and what this deck keeps of its answers.
//!
//! The database belongs to the host: the avionics hold only the points of the flight
//! plan, copied out of it, so a plan stays flyable when the database changes under it.
//!
//! The shared core lends its records for as long as a question lasts. A page or a plan of this
//! deck keeps them longer, so here they own their text. Where the core knows something about a
//! record, the record is lent to it and the core is asked.

mod airport;
mod around;
mod questions;
mod records;

use avionics_base::memory::Name;
pub use avionics_base::memory::{Full, Ident};
pub use avionics_base::navdata::{
    AirportCriteria, AirportMark, AirportService, AirportSize, AirspaceClass, AirwayLevel,
    AltitudeLimit, ApproachGuidance, COMMON_TRAFFIC, Database, FixRole, FrequencyUse, FuelKind,
    Holds, NEAREST_NM, NavPoint, NavaidKind, NavaidMark, Obstacle, PathPoint, PlaceName, PointKind,
    ProcedureKind, ProcedureLeg, Region, RunwayLights, RunwaySurface, Site, StationClass, Surface,
    SurfaceKind, TerminalChartKind, TimeZone, Traffic, Usage, UserSymbol, WantedSurface,
    final_course,
};

pub use airport::{Airport, AirportFrequency, Runway, RunwayEnd};
pub use around::{Around, Wanted, main_course};
pub use questions::{EmptyNavDb, NavDb};
pub use records::{
    Airspace, AirwayLeg, ChartScale, DirectoryEntry, Edition, ProcedureHead, PublishedRoute,
    SatelliteChannel, StationFacts, SurfacePart, TerminalChart, Voice, surrounds,
};

/// `text` as the name of a point. A longer one is cut: it is only read by people, and a point
/// must not be missing for the length of its name. An identifier is never cut.
#[must_use]
pub fn place_name(text: &str) -> PlaceName {
    cut(text)
}

/// `text` as the state or country of a point, cut as a name is.
#[must_use]
pub fn region(text: &str) -> Region {
    cut(text)
}

/// As much of the beginning of `text` as there is room for, in whole letters.
fn cut<const N: usize>(text: &str) -> Name<N> {
    let ends = text
        .char_indices()
        .map(|(at, letter)| at + letter.len_utf8());
    let end = ends.take_while(|end| *end <= N).last().unwrap_or(0);
    Name::new(text.get(..end).unwrap_or_default()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
