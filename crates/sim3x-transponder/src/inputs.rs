//! What the lines of the unit carry in one moment.

use sim3x_lines::{PositionReport, ToTransponder};

use crate::FlightSigns;

/// Everything the unit is told in one step. It is all there is for it: what is absent here is
/// missing, whatever was there a step before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    /// It has its supply. Whoever watches the supply judges its volts and its short dips.
    pub is_fed: bool,
    /// What the line from the display brings, if anything does. It is taken as the source of
    /// the pressure altitude (assumed).
    pub display: Option<ToTransponder>,
    /// What the navigator reports, if it has a position.
    pub position: Option<PositionReport>,
    /// What tells flight from standing on the ground, beside the navigator's speed.
    pub flight: FlightSigns,
    /// An interrogation has just been answered, as whoever plays the radar tells.
    pub has_answered: bool,
    /// The receivers hear a ground station.
    pub hears_station: bool,
    /// The light that suits a screen in this cockpit, as a share of the full light. Without it
    /// the screen has all its light.
    pub cockpit_light: Option<f64>,
    /// Outside air temperature, Celsius, where an air data computer supplies it.
    pub outside_air_c: Option<f64>,
    /// The key that takes figures back is down.
    pub clear_is_down: bool,
}

impl Inputs {
    /// A unit with its supply or without that is told nothing else.
    pub const fn only(is_fed: bool) -> Self {
        Self {
            is_fed,
            display: None,
            position: None,
            flight: FlightSigns::NONE,
            has_answered: false,
            hears_station: false,
            cockpit_light: None,
            outside_air_c: None,
            clear_is_down: false,
        }
    }
}
