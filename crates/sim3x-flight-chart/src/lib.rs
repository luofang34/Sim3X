//! What the avionics have of a flight, as [`sim3x_chart`] draws it: the lines and the points of a
//! plan, and what their database knows of a point.
//!
//! Every unit with a map asks here, so none shows a plan otherwise than the others do.

mod known;
mod plan;

pub use known::{known, main_course};
pub use plan::{legs, points};
