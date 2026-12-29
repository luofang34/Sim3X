//! The page on which the crew plans its fuel (sec. 14.5).

use super::{AirView, StretchView};
use crate::home::{FuelNumber, FuelPage, UtilityKey};
use crate::navigator::Navigator;
use crate::number::NumberEntry;

/// The page, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FuelView {
    /// The one with all that is set.
    Shown(FuelShown),
    /// The keypad for one of the numbers.
    Number(FuelNumber, NumberEntry),
    /// What is worked out.
    Results(FuelResultsView),
}

impl FuelView {
    /// What stands over both pages.
    pub const fn title() -> &'static str {
        UtilityKey::FuelPlan.as_str()
    }
}

/// What the page begins with (fig. 14-27 and 14-33).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FuelShown {
    /// The stretch.
    pub stretch: Option<StretchView>,
    /// It takes what the unit is told, and no number is a key.
    pub uses_sensors: bool,
    /// The numbers in the order of [`FuelNumber::ALL`], in the units of the crew.
    pub numbers: [Option<f64>; 3],
}

/// What is worked out (fig. 14-28 and 14-36). None stands for dashes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FuelResultsView {
    /// The stretch.
    pub stretch: Option<StretchView>,
    /// The fuel that it needs, in the unit of the crew.
    pub required: Option<f64>,
    /// What is left at its end. Below zero so much is missing.
    pub left: Option<f64>,
    /// For how long that lasts, seconds.
    pub reserve_s: Option<f64>,
    /// How far all of it lasts, nautical miles.
    pub range_nm: Option<f64>,
    /// How far one unit of it lasts, nautical miles.
    pub efficiency_nm: Option<f64>,
    /// For how long all of it lasts, seconds.
    pub endurance_s: Option<f64>,
}

impl FuelResultsView {
    /// The names of what depends on the stretch. That of the point where it ends follows.
    pub const AT_END: [&str; 3] = ["Fuel Req to", "Fuel at", "Reserve at"];
    /// The names of the rest.
    pub const NAMES: [&str; 3] = ["Range", "Efficiency", "Endurance"];
}

impl FuelShown {
    /// The key that has it take what the unit is told.
    pub const SENSORS: &str = AirView::SENSORS;
}

impl Navigator {
    pub(super) fn fuel_view(&self, page: FuelPage) -> FuelView {
        match page {
            FuelPage::Shown => FuelView::Shown(FuelShown {
                stretch: self.stretch_view(),
                uses_sensors: self.session.fuel.uses_sensors,
                numbers: FuelNumber::ALL.map(|number| self.fuel_in_units(number)),
            }),
            FuelPage::Number(number, entry) => FuelView::Number(number, entry),
            FuelPage::Results => FuelView::Results(self.fuel_results_view()),
        }
    }

    fn fuel_results_view(&self) -> FuelResultsView {
        let results = self.fuel_results();
        let litre = self
            .memory
            .settings
            .units
            .fuel
            .of_litres(1.0, self.setup.fuel_density);
        FuelResultsView {
            stretch: self.stretch_view(),
            required: results.required_l.map(|litres| litres * litre),
            left: results.left_l.map(|litres| litres * litre),
            reserve_s: results.reserve_s,
            range_nm: results.range_nm,
            efficiency_nm: results.nm_per_litre.map(|nm| nm / litre),
            endurance_s: results.endurance_s,
        }
    }
}
