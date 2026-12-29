//! The page for density altitude, true airspeed and winds (190-01004-03 Rev. P, sec. 14.6).
//!
//! It begins with what the unit is told, or with what the crew enters instead. Assumed, because no
//! document that was searched tells it: a unit that has just started uses what it is told, whatever
//! that is stays as the first entries when the crew turns that off, and none of it outlasts the
//! power.

pub(crate) mod atmosphere;

use sim3x_lines::{Direction, PressureAltitude, Refused};

use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::units::PressureUnit;

use super::UtilityPage;
use atmosphere::{Flown, pressure_altitude_ft, wind};

/// How many values the page begins with at most.
pub(crate) const AIR_INPUTS: usize = 7;
/// The settings of an altimeter that it takes. Assumed: no document that was searched tells them.
const SETTINGS_INHG: core::ops::RangeInclusive<f64> = 27.5..=31.5;

/// A value with which the page begins (fig. 14-37 and 14-39).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AirInput {
    /// The pressure altitude, feet. It is only told and never entered.
    PressureAltitude,
    /// What the altimeter shows, feet.
    IndicatedAltitude,
    /// Its setting, inches of mercury.
    Setting,
    /// The calibrated airspeed, knots.
    Airspeed,
    /// The temperature with the heat of the speed, Celsius.
    Temperature,
    /// The track, degrees as the crew wants them counted.
    Track,
    /// The heading, degrees like those.
    Heading,
    /// The speed over the ground, knots.
    GroundSpeed,
}

impl AirInput {
    /// Those that the crew enters, in the order of the page.
    const ENTERED: [Self; AIR_INPUTS] = [
        Self::IndicatedAltitude,
        Self::Setting,
        Self::Airspeed,
        Self::Temperature,
        Self::Track,
        Self::Heading,
        Self::GroundSpeed,
    ];

    /// Those of the page. With a pressure altitude nobody needs the setting of an altimeter.
    pub(crate) const fn shown(uses_sensors: bool) -> [Option<Self>; AIR_INPUTS] {
        let [altitude, setting] = if uses_sensors {
            [Some(Self::PressureAltitude), None]
        } else {
            [Some(Self::IndicatedAltitude), Some(Self::Setting)]
        };
        [
            altitude,
            setting,
            Some(Self::Airspeed),
            Some(Self::Temperature),
            Some(Self::Track),
            Some(Self::Heading),
            Some(Self::GroundSpeed),
        ]
    }

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PressureAltitude => "Pressure ALT",
            Self::IndicatedAltitude => "Indicated ALT",
            Self::Setting => "BARO",
            Self::Airspeed => "CAS",
            Self::Temperature => "TAT",
            Self::Track => "TRK",
            Self::Heading => "HDG",
            Self::GroundSpeed => "Ground Speed",
        }
    }

    /// Whether it can be below zero (fig. 14-41 and 14-44).
    pub const fn has_sides(self) -> bool {
        matches!(self, Self::IndicatedAltitude | Self::Temperature)
    }
}

/// A touch of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AirTouch {
    /// 'Use Sensor Data'.
    Sensors,
    /// The key of a value.
    Input(AirInput),
}

/// What the crew has set there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AirPlan {
    pub(crate) uses_sensors: bool,
    /// What was entered, in the order of [`AirInput::ENTERED`].
    entered: [Option<f64>; AIR_INPUTS],
}

impl Default for AirPlan {
    fn default() -> Self {
        Self {
            uses_sensors: true,
            entered: [None; AIR_INPUTS],
        }
    }
}

/// What the page works out (fig. 14-40). None stands for dashes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct AirResults {
    pub(crate) density_ft: Option<f64>,
    pub(crate) true_kt: Option<f64>,
    /// From where the wind blows, degrees counted as the crew wants them, and knots.
    pub(crate) wind: Option<(f64, f64)>,
    /// How much of it blows against the nose, knots.
    pub(crate) head_kt: Option<f64>,
}

impl Navigator {
    pub(super) fn touch_air(&mut self, touch: AirTouch) -> Result<(), Refused> {
        let uses_sensors = self.session.air.uses_sensors;
        match touch {
            AirTouch::Sensors if uses_sensors => {
                let entered = AirInput::ENTERED.map(|input| self.sensed(input));
                self.session.air = AirPlan {
                    uses_sensors: false,
                    entered,
                };
            }
            AirTouch::Sensors => self.session.air.uses_sensors = true,
            AirTouch::Input(input) if !uses_sensors && AirInput::ENTERED.contains(&input) => {
                let shown = self
                    .air_input(input)
                    .map(|value| self.in_units(input, value));
                let entry = NumberEntry::limited(shown.map(f64::abs), self.figures_of(input));
                let is_minus = shown.is_some_and(|shown| shown < 0.0);
                self.open_utility(UtilityPage::AirEntry(input, entry, is_minus));
            }
            AirTouch::Input(_) => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// A value with which the page begins.
    pub(crate) fn air_input(&self, input: AirInput) -> Option<f64> {
        let air = self.session.air;
        if air.uses_sensors {
            return self.sensed(input);
        }
        let mut entered = AirInput::ENTERED.into_iter().zip(air.entered);
        entered.find(|(one, _)| *one == input)?.1
    }

    /// What the unit is told. The airspeed is the indicated one.
    fn sensed(&self, input: AirInput) -> Option<f64> {
        let told = self.inputs.sensors;
        let direction = |true_one| Some(self.angle(true_one)?.direction.get());
        match input {
            AirInput::PressureAltitude => self.inputs.pressure_altitude.map(PressureAltitude::get),
            AirInput::IndicatedAltitude => told.altitude_ft,
            AirInput::Setting => told.setting_inhg,
            AirInput::Airspeed => told.indicated_kt,
            AirInput::Temperature => told.total_c,
            AirInput::Track => direction(self.position()?.track?),
            AirInput::Heading => direction(self.true_heading()?),
            AirInput::GroundSpeed => Some(self.position()?.ground_speed?.get()),
        }
    }

    pub(crate) fn air_results(&self) -> AirResults {
        let input = |input| self.air_input(input);
        let altitude_ft = if self.session.air.uses_sensors {
            input(AirInput::PressureAltitude)
        } else {
            input(AirInput::IndicatedAltitude)
                .zip(input(AirInput::Setting))
                .map(|(indicated_ft, inhg)| pressure_altitude_ft(indicated_ft, inhg))
        };
        let flown = altitude_ft
            .zip(input(AirInput::Airspeed))
            .zip(input(AirInput::Temperature))
            .map(|((altitude_ft, kt), total_c)| Flown::of(altitude_ft, kt, total_c));
        let heading = input(AirInput::Heading);
        let ground = input(AirInput::Track).zip(input(AirInput::GroundSpeed));
        let through = heading.zip(flown.map(|flown| flown.true_kt));
        let wind = ground
            .zip(through)
            .map(|(ground, through)| wind(ground, through));
        AirResults {
            density_ft: flown.map(|flown| flown.density_ft),
            true_kt: flown.map(|flown| flown.true_kt),
            wind,
            head_kt: wind
                .zip(heading)
                .map(|((from, kt), heading)| kt * libm::cos((from - heading).to_radians())),
        }
    }

    /// 'Enter' on the keypad for one of the values.
    pub(crate) fn enter_air(
        &mut self,
        input: AirInput,
        entry: &NumberEntry,
        is_minus: bool,
    ) -> Result<(), Refused> {
        let value = entry.value().ok_or(Refused::KeyInhibited)?;
        let value = self.of_units(input, if is_minus { -value } else { value });
        let is_possible = match input {
            AirInput::PressureAltitude | AirInput::IndicatedAltitude => {
                PressureAltitude::new(value).is_ok()
            }
            AirInput::Setting => SETTINGS_INHG.contains(&value),
            AirInput::Track | AirInput::Heading => Direction::new(value).is_ok(),
            AirInput::Airspeed | AirInput::Temperature | AirInput::GroundSpeed => true,
        };
        if !is_possible {
            return Err(Refused::ValueOutOfRange);
        }
        let mut entered = AirInput::ENTERED
            .into_iter()
            .zip(&mut self.session.air.entered);
        if let Some((_, entered)) = entered.find(|(one, _)| *one == input) {
            *entered = Some(value);
        }
        self.session.pages.back();
        Ok(())
    }

    /// `value` in the units of the crew.
    pub(crate) fn in_units(&self, input: AirInput, value: f64) -> f64 {
        match input {
            AirInput::Temperature => self.memory.settings.units.temperature.of_celsius(value),
            _ => value * self.unit_of(input),
        }
    }

    /// The same back from them.
    fn of_units(&self, input: AirInput, value: f64) -> f64 {
        match input {
            AirInput::Temperature => self.memory.settings.units.temperature.to_celsius(value),
            _ => value / self.unit_of(input),
        }
    }

    /// What one of the unit's own is in that of the crew.
    const fn unit_of(&self, input: AirInput) -> f64 {
        let units = &self.memory.settings.units;
        match input {
            AirInput::PressureAltitude | AirInput::IndicatedAltitude => units.altitude.of_a_foot(),
            AirInput::Setting => units.pressure.of_an_inch(),
            AirInput::Airspeed | AirInput::GroundSpeed => units.distance.of_a_mile(),
            AirInput::Temperature | AirInput::Track | AirInput::Heading => 1.0,
        }
    }

    /// How many figures it has at most, before the point and after it.
    const fn figures_of(&self, input: AirInput) -> [u32; 2] {
        match (input, self.memory.settings.units.pressure) {
            (AirInput::PressureAltitude | AirInput::IndicatedAltitude, _) => [5, 0],
            (AirInput::Setting, PressureUnit::Inches) => [2, 2],
            (AirInput::Setting, PressureUnit::Hectopascals | PressureUnit::Millibars) => [4, 0],
            _ => [3, 0],
        }
    }
}
