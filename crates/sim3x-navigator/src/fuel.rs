//! The fuel as the crew enters it.

mod work;

use serde::{Deserialize, Serialize};
use sim3x_lines::Refused;

/// Litres in a US gallon.
const LITRES: f64 = 3.785_411_784;
/// Litres in an imperial gallon.
const IMPERIAL_LITRES: f64 = 4.546_09;
/// Kilograms in a pound.
const POUND_KG: f64 = 0.453_592_37;

/// How much a litre of the fuel weighs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FuelDensity(f64);

impl FuelDensity {
    /// Aviation gasoline. Assumed: no document at hand says with what the unit reckons.
    pub const GASOLINE: Self = Self(0.72);

    /// So many kilograms in a litre.
    ///
    /// # Errors
    ///
    /// Returns [`Refused::ValueOutOfRange`] below 0.5 and above 1.
    pub fn new(kg_per_litre: f64) -> Result<Self, Refused> {
        if (0.5..=1.0).contains(&kg_per_litre) {
            Ok(Self(kg_per_litre))
        } else {
            Err(Refused::ValueOutOfRange)
        }
    }
}

/// The unit in which fuel is shown and entered (NSY-038).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FuelUnit {
    /// US gallons.
    #[default]
    Gallons,
    /// Imperial gallons.
    ImperialGallons,
    /// Kilograms.
    Kilograms,
    /// Litres.
    Litres,
    /// Pounds.
    Pounds,
}

impl FuelUnit {
    /// Every unit, in the order of the list.
    pub const ALL: &'static [Self] = &[
        Self::Gallons,
        Self::ImperialGallons,
        Self::Kilograms,
        Self::Litres,
        Self::Pounds,
    ];
    /// Their words in the list.
    pub const WORDS: &'static [&'static str] = &[
        "Gallons (GAL)",
        "Imperial Gallons (IG)",
        "Kilograms (KG)",
        "Liters (LT)",
        "Pounds (LB)",
    ];

    /// Its sign.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gallons => "GAL",
            Self::ImperialGallons => "IG",
            Self::Kilograms => "KG",
            Self::Litres => "LT",
            Self::Pounds => "LB",
        }
    }

    fn litres(self, density: FuelDensity) -> f64 {
        match self {
            Self::Gallons => LITRES,
            Self::ImperialGallons => IMPERIAL_LITRES,
            Self::Kilograms => 1.0 / density.0,
            Self::Litres => 1.0,
            Self::Pounds => POUND_KG / density.0,
        }
    }

    /// So many litres in this unit.
    pub(crate) fn of_litres(self, litres: f64, density: FuelDensity) -> f64 {
        litres / self.litres(density)
    }

    pub(crate) fn to_litres(self, value: f64, density: FuelDensity) -> f64 {
        value * self.litres(density)
    }
}

/// A value of the fuel that the crew enters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FuelField {
    /// What is on board.
    OnBoard,
    /// What is used in an hour.
    Flow,
    /// What is on board with full tanks.
    Full,
    /// What is on board with the tanks filled to their tabs.
    Tabs,
}

impl FuelField {
    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OnBoard => "Fuel on Board",
            Self::Flow => "Fuel Flow",
            Self::Full => "Fuel Full Capacity",
            Self::Tabs => "Fuel Tab Capacity",
        }
    }

    /// The places of its keypad (fig. 1-13, 1-15, 14-30 and 14-31).
    pub(crate) const fn places(self) -> [u32; 2] {
        match self {
            Self::OnBoard | Self::Full | Self::Tabs => [4, 0],
            Self::Flow => [3, 1],
        }
    }
}

/// The values, litres, and litres in an hour for the flow. That they stay over power off is
/// assumed.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Fuel {
    on_board: Option<f64>,
    flow: Option<f64>,
    full: Option<f64>,
    tabs: Option<f64>,
}

impl Fuel {
    /// The value in `field`, litres. None before it was entered.
    pub const fn litres(&self, field: FuelField) -> Option<f64> {
        match field {
            FuelField::OnBoard => self.on_board,
            FuelField::Flow => self.flow,
            FuelField::Full => self.full,
            FuelField::Tabs => self.tabs,
        }
    }

    pub(crate) const fn set(&mut self, field: FuelField, litres: f64) {
        let place = match field {
            FuelField::OnBoard => &mut self.on_board,
            FuelField::Flow => &mut self.flow,
            FuelField::Full => &mut self.full,
            FuelField::Tabs => &mut self.tabs,
        };
        *place = Some(litres);
    }
}
