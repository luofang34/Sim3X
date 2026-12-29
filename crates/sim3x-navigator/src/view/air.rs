//! The page for density altitude, true airspeed and winds (sec. 14.6).

use sim3x_lines::Direction;

use super::Angle;
use crate::home::{AIR_INPUTS, AirInput};
use crate::navigator::Navigator;

/// What the page begins with (fig. 14-37 and 14-39).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirView {
    /// It takes what the unit is told, and no value is a key.
    pub uses_sensors: bool,
    /// The values, in the units of the crew. A value of none stands for dashes.
    pub values: [Option<(AirInput, Option<f64>)>; AIR_INPUTS],
}

impl AirView {
    /// The title of this page and of that with what is worked out.
    pub const TITLE: &str = "Utilities - DALT / TAS / Winds";
    /// The three lines over the switch.
    pub const PLANNING: [&str; 3] = ["FOR PLANNING", "PURPOSES", "ONLY"];
    /// The switch.
    pub const SENSORS: &str = "Use Sensor\nData";
}

/// What is worked out (fig. 14-40). None stands for dashes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirResultsView {
    /// The altitude at which the standard atmosphere is as dense, feet.
    pub density_ft: Option<f64>,
    /// The true airspeed, knots.
    pub true_kt: Option<f64>,
    /// From where the wind blows, and how strong it is, knots.
    pub wind: Option<(Angle, f64)>,
    /// How much of it blows against the nose, knots. Below zero it blows from behind.
    pub head_kt: Option<f64>,
}

impl AirResultsView {
    /// The names of what stands over the wind along the aircraft.
    pub const NAMES: [&str; 4] = ["Density ALT", "TAS", "Wind Direction", "Wind Speed"];

    /// The name of the wind along the aircraft. No figure shows one from behind; its name is
    /// taken from the text of the section.
    pub fn along(&self) -> &'static str {
        if self.head_kt.is_some_and(|knots| libm::round(knots) < 0.0) {
            "Tail Wind Component"
        } else {
            "Head Wind Component"
        }
    }
}

impl Navigator {
    pub(super) fn air_view(&self) -> AirView {
        let uses_sensors = self.session.air.uses_sensors;
        AirView {
            uses_sensors,
            values: AirInput::shown(uses_sensors).map(|input| {
                let input = input?;
                let value = self.air_input(input);
                Some((input, value.map(|value| self.in_units(input, value))))
            }),
        }
    }

    pub(super) fn air_results_view(&self) -> AirResultsView {
        let results = self.air_results();
        let from = self.memory.settings.units.angle;
        AirResultsView {
            density_ft: results.density_ft,
            true_kt: results.true_kt,
            wind: results.wind.and_then(|(deg, knots)| {
                let direction = Direction::new(deg).ok()?;
                Some((Angle { direction, from }, knots))
            }),
            head_kt: results.head_kt,
        }
    }
}
