//! What the unit keeps while it has no power.

use serde::{Deserialize, Serialize};

use crate::database::{DATABASES, Databases};
use crate::fuel::Fuel;
use crate::home::TimerSettings;
use crate::radios::Radios;
use crate::settings::Settings;

/// All that is kept.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    /// The radios.
    pub radios: Radios,
    /// The databases inside the unit.
    pub databases: Databases,
    /// The fuel.
    pub fuel: Fuel,
    /// What is set on the System pages.
    pub settings: Settings,
    /// What is set for the timer.
    #[serde(default)]
    pub timer: TimerSettings,
}

impl Memory {
    /// What a unit has that was never worked, with its radios on these channels.
    pub fn new(radios: Radios) -> Self {
        Self {
            radios,
            databases: [None; DATABASES],
            fuel: Fuel::default(),
            settings: Settings::default(),
            timer: TimerSettings::default(),
        }
    }
}
