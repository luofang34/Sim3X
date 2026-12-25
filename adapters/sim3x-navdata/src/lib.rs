//! The navigation database of the Sim3X flight deck, over the data a simulator host has.
//!
//! [`Sim3xNavDb`] answers `sim3x`'s [`NavDb`](sim3x_avionics::navdata::NavDb). Airports, runways,
//! frequencies and magnetic variation come from data embedded in the program. The rest is
//! optional and comes in [`Parts`]: a waypoint pack, a procedure pack, an airspace archive,
//! an obstacle file and a source of terrain heights. A query a missing part would answer
//! returns nothing; it never fails.
//!
//! Everything is read once and never changes afterwards, so a database can be shared
//! between threads and no query waits for another.
//!
//! A [`DatabaseFile`] is a database before it is read: on a memory card, from which a unit may
//! install it.

mod airports;
mod airspace;
mod airways;
mod archive;
mod card;
mod cycles;
mod database;
#[cfg(any(test, feature = "demo"))]
pub mod demo;
mod directory;
mod editions;
mod error;
#[cfg(test)]
mod fixtures;
mod grid;
mod landings;
mod marks;
mod navaids;
mod obstacles;
mod off_route;
mod parts;
mod places;
mod procedures;
mod published;
#[cfg(test)]
mod shown;
mod sums;
mod surface;
mod terminal;
mod terrain;
mod vector_tile;
mod zones;

pub use card::DatabaseFile;
pub use cycles::cycles_in_force_blocking;
pub use database::Sim3xNavDb;
pub use error::{LegProblem, NavDataError};
pub use parts::Parts;
pub use terrain::{EllipsoidalTerrain, TerrainHeights};
