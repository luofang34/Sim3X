//! The units one aircraft has and another one lacks.

use serde::{Deserialize, Serialize};

/// A detector of carbon monoxide in the cabin, which measures the pressure there too.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoDetector {
    /// The crew is cautioned while there is more than so much, parts per million, once it has
    /// lasted for so many minutes.
    pub cautions: [(f64, f64); 4],
}

impl Default for CoDetector {
    /// The amounts and times of the detector the maker of the display offers.
    fn default() -> Self {
        Self {
            cautions: [(30.0, 120.0), (50.0, 60.0), (100.0, 10.0), (300.0, 0.0)],
        }
    }
}

/// What one aircraft has and another one lacks; none of it by default. The display shows
/// nothing of a unit that is not here, nor misses it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Fitted {
    /// A detector of carbon monoxide.
    pub co_detector: Option<CoDetector>,
    /// The unit through which the landing and the taxi lights flash.
    pub lights_controller: bool,
    /// A landing gear that is retracted in flight, and tells when it is down.
    pub retractable_gear: bool,
    /// An autopilot of another maker, which follows the heading the display tells it. The
    /// display then has none of its own, and no flight director.
    pub other_autopilot: bool,
    /// A probe that measures the angle of attack.
    pub incidence_probe: bool,
    /// The crew is reminded on the ground of an altimeter that is not set to the field.
    pub baro_reminder: bool,
}
