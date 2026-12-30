//! What the avionics have of a flight, as [`sim3x_chart`] draws it: the lines and the points of a
//! plan, what their database knows of a point, and what it knows around a map.
//!
//! Every unit with a map asks here, so none shows a plan otherwise than the others do. Which
//! things its map shows at which range is each unit's own affair.

mod around;
mod known;
mod plan;

pub use around::{Around, Wanted};
pub use known::{known, main_course};
pub use plan::{legs, points};
