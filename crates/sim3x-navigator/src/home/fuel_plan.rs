//! The page on which the crew plans its fuel (190-01004-03 Rev. P, sec. 14.5).
//!
//! What it works out is defined in 190-02046-01 Rev. A, sec. 5.9, "Fuel Statistics". Assumed,
//! because no document that was searched tells it: the ground speed that was entered does not
//! outlast the power, and a page that nobody has touched takes what the crew has entered and not
//! the sensors.

use sim3x_lines::{Miles, Refused};

use crate::fuel::{FuelField, FuelUnit};
use crate::navigator::Navigator;
use crate::number::NumberEntry;

use super::{StretchPlan, UtilityPage};

const HOUR_S: f64 = 3_600.0;

/// A number with which the page begins (fig. 14-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FuelNumber {
    /// The fuel on board.
    OnBoard,
    /// What is used in an hour.
    Flow,
    /// The speed over the ground.
    GroundSpeed,
}

impl FuelNumber {
    /// All, in the order of the page.
    pub const ALL: [Self; 3] = [Self::OnBoard, Self::Flow, Self::GroundSpeed];

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OnBoard => FuelField::OnBoard.as_str(),
            Self::Flow => FuelField::Flow.as_str(),
            Self::GroundSpeed => "Ground Speed",
        }
    }

    /// How many figures it has at most, before the point and after it (fig. 14-30 to 14-32).
    const fn places(self) -> [u32; 2] {
        match self {
            Self::OnBoard => FuelField::OnBoard.places(),
            Self::Flow => FuelField::Flow.places(),
            Self::GroundSpeed => [3, 0],
        }
    }
}

/// A touch of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FuelTouch {
    /// 'Use Sensor Data'.
    Sensors,
    /// The key of a number.
    Number(FuelNumber),
}

/// The page, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FuelPage {
    /// The one with all that is set.
    Shown,
    /// The keypad for one of the numbers.
    Number(FuelNumber, NumberEntry),
    /// What is worked out.
    Results,
}

/// What the crew has set there. The fuel is that of the start pages.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct FuelPlan {
    pub(crate) uses_sensors: bool,
    ground_kt: Option<f64>,
    pub(crate) stretch: StretchPlan,
}

/// What the page works out. None stands for dashes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct FuelResults {
    /// What the stretch itself needs, litres.
    pub(crate) required_l: Option<f64>,
    /// What is left at its end, litres. Below zero so much is missing.
    pub(crate) left_l: Option<f64>,
    /// For how long that lasts, seconds.
    pub(crate) reserve_s: Option<f64>,
    /// How far all of it lasts, nautical miles.
    pub(crate) range_nm: Option<f64>,
    /// How far a litre lasts, nautical miles.
    pub(crate) nm_per_litre: Option<f64>,
    /// For how long all of it lasts, seconds.
    pub(crate) endurance_s: Option<f64>,
}

impl Navigator {
    pub(super) fn touch_fuel(&mut self, touch: FuelTouch) -> Result<(), Refused> {
        match touch {
            FuelTouch::Sensors => self.session.fuel.uses_sensors = !self.session.fuel.uses_sensors,
            FuelTouch::Number(number) if !self.session.fuel.uses_sensors => {
                let entry = NumberEntry::new(self.fuel_in_units(number), number.places());
                self.open_utility(UtilityPage::Fuel(FuelPage::Number(number, entry)));
            }
            FuelTouch::Number(_) => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// One of the numbers with which the page begins: litres, litres in an hour, or knots.
    fn fuel_number(&self, number: FuelNumber) -> Option<f64> {
        let (plan, told) = (&self.session.fuel, &self.inputs.sensors);
        let litres = |gallons| FuelUnit::Gallons.to_litres(gallons, self.setup.fuel_density);
        match (number, plan.uses_sensors) {
            (FuelNumber::OnBoard, true) => told.fuel_gal.map(litres),
            (FuelNumber::OnBoard, false) => self.memory.fuel.litres(FuelField::OnBoard),
            (FuelNumber::Flow, true) => told.flow_gph.map(litres),
            (FuelNumber::Flow, false) => self.memory.fuel.litres(FuelField::Flow),
            (FuelNumber::GroundSpeed, true) => Some(self.position()?.ground_speed?.get()),
            (FuelNumber::GroundSpeed, false) => plan.ground_kt,
        }
    }

    /// The same in the units of the crew.
    pub(crate) fn fuel_in_units(&self, number: FuelNumber) -> Option<f64> {
        let value = self.fuel_number(number)?;
        let units = &self.memory.settings.units;
        Some(match number {
            FuelNumber::OnBoard | FuelNumber::Flow => {
                units.fuel.of_litres(value, self.setup.fuel_density)
            }
            FuelNumber::GroundSpeed => value * units.distance.of_a_mile(),
        })
    }

    /// 'Enter' on the keypad for one of the numbers.
    pub(super) fn enter_fuel_number(
        &mut self,
        number: FuelNumber,
        entry: &NumberEntry,
    ) -> Result<(), Refused> {
        let value = entry.value().ok_or(Refused::KeyInhibited)?;
        let units = self.memory.settings.units;
        let litres = units.fuel.to_litres(value, self.setup.fuel_density);
        match number {
            FuelNumber::OnBoard => self.memory.fuel.set(FuelField::OnBoard, litres),
            FuelNumber::Flow => self.memory.fuel.set(FuelField::Flow, litres),
            FuelNumber::GroundSpeed => {
                self.session.fuel.ground_kt = Some(value / units.distance.of_a_mile());
            }
        }
        self.session.pages.back();
        Ok(())
    }

    /// The fuel that the crew has entered goes down by the flow that it has entered, or by the
    /// one that is measured (190-02327-03 Rev. H, "Fuel Planning").
    pub(crate) fn burn_fuel(&mut self, step_s: f64) {
        let on_board = self.memory.fuel.litres(FuelField::OnBoard);
        if let Some((litres, flow)) = on_board.zip(self.fuel_number(FuelNumber::Flow)) {
            let left = (litres - flow * step_s / HOUR_S).max(0.0);
            self.memory.fuel.set(FuelField::OnBoard, left);
        }
    }

    pub(crate) fn fuel_results(&self) -> FuelResults {
        let on_board = self.fuel_number(FuelNumber::OnBoard);
        let flow = self.fuel_number(FuelNumber::Flow);
        let ground_kt = self.fuel_number(FuelNumber::GroundSpeed);
        let hours = |way: Option<Miles>| {
            let ground_kt = ground_kt.filter(|kt| *kt > 0.0)?;
            Some(way?.get() / ground_kt)
        };
        let facts = self.stretch_facts();
        let own_h = hours(facts.and_then(|facts| facts.distance));
        let total_h = hours(facts.and_then(|facts| facts.total));
        let used = |hours: Option<f64>| Some(hours? * flow?);
        let burnt = flow.filter(|flow| *flow > 0.0);
        let endurance_h = on_board.zip(burnt).map(|(litres, flow)| litres / flow);
        let endurance = endurance_h.zip(total_h);
        FuelResults {
            required_l: used(own_h),
            left_l: on_board.zip(used(total_h)).map(|(all, used)| all - used),
            reserve_s: endurance.map(|(lasts_h, total_h)| (lasts_h - total_h) * HOUR_S),
            range_nm: endurance_h.zip(ground_kt).map(|(hours, kt)| hours * kt),
            nm_per_litre: ground_kt.zip(burnt).map(|(kt, flow)| kt / flow),
            endurance_s: endurance_h.map(|hours| hours * HOUR_S),
        }
    }
}
