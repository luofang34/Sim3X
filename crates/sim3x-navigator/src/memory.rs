//! What the unit keeps while it has no power.

use serde::{Deserialize, Serialize};

use crate::database::{DATABASES, Databases};
use crate::fuel::Fuel;
use crate::home::{DescentSettings, Reminders, TimerSettings, TripSettings};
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
    /// What starts the timer of the trip, and makes a time that of the departure.
    #[serde(default)]
    pub trip: TripSettings,
    /// What is set for the descent.
    #[serde(default)]
    pub descent: DescentSettings,
    /// The messages that the crew has written for itself.
    #[serde(default)]
    pub reminders: Reminders,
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
            trip: TripSettings::default(),
            descent: DescentSettings::default(),
            reminders: Reminders::default(),
        }
    }
}
