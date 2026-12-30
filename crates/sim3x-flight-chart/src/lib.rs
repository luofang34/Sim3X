//! What the avionics have of a flight, as [`sim3x_chart`] draws it: the lines and the points of a
//! plan, what their database knows of a point and around a map, and where the aircraft comes to the
//! altitude that is selected.
//!
//! Every unit with a map asks here, so none shows a plan otherwise than the others do.

mod around;
mod known;
mod levels;
mod overlays;
mod plan;

pub use around::{airspace, airspaces, airways, grounds, points_around, runway_ends, runways};
pub use known::known;
pub use levels::levels_off;
pub use overlays::{
    cloud_tops, fuel_rings, lightning, metars, obstacles, radar, restrictions, traffic,
};
pub use plan::{led_to, legs, points};
