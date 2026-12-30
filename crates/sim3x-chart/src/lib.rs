//! What a map shows over its ground: airports, navaids, airspaces, airways, the flight plan, the
//! tracks and the rings round the aircraft.
//!
//! The caller lends all that is drawn, for one picture: the places, the projection and how they
//! are to look. It leaves out what its crew has hidden, and it asks its own database. Nothing
//! here knows a page, a key or a setting, so every unit with a map can draw with it.

pub mod airports;
pub mod airspace;
pub mod airways;
pub mod lines;
pub mod lost;
mod names;
mod outline;
pub mod overlays;
pub mod points;
pub mod rings;
mod room;
pub mod route;
mod style;
pub mod surface;
pub mod symbols;
pub mod tracks;

pub use names::Letters;
pub use outline::{may_show, traced};
pub use room::{Plates, Room};
