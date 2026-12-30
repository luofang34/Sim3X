//! The avionics: everything the displays show, and everything their pilots have set.
//!
//! One suite runs beside the sensors. A display draws from a copy of it and sends back
//! commands, so any number of displays agree.

pub mod advisories;
pub mod afcs;
pub mod alerts;
pub mod beside;
pub mod checks;
mod commands;
pub mod configuration;
pub mod cross_fill;
pub mod emergency_glide;
pub mod engine;
mod fitted;
pub mod flight;
pub mod fms;
pub mod glide;
pub mod hazards;
pub mod lamps;
pub mod load;
pub mod log_row;
pub mod logs;
pub mod memory;
pub mod messages;
pub mod mode_lamps;
pub mod mode_words;
pub mod nav;
pub mod proximity;
pub mod radios;
pub mod receiver;
pub mod safe;
pub mod selections;
pub mod settings;
mod standing;
mod status;
mod step;
pub mod tanks;
pub mod timers;
pub mod updates;
pub mod vnav;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::aircraft::Aircraft;
use crate::navdata::NavPoint;
use crate::sensed::Sensed;

use advisories::Advisories;
use afcs::Afcs;
use alerts::Alerts;
pub use avionics_systems::light;
use checks::Checks;
use cross_fill::CrossFills;
use emergency_glide::EmergencyGlide;
use engine::EngineMonitor;
use flight::FlightData;
use fms::Fms;
use glide::Glide;
use hazards::Hazards;
use load::Load;
use logs::Logs;
use messages::Installed;
use nav::Nav;
use proximity::Proximity;
use radios::Radios;
use receiver::Receiver;
use safe::SafeAltitudes;
use selections::Selections;
use settings::Settings;
pub use status::{AhrsInput, DisplayPower, Reversion, Status};
use tanks::TankTimer;
use timers::Timers;
use updates::Updates;
use vnav::Vnav;

/// Seconds between two looks at the database for the airports around.
const AROUND_EVERY_S: f64 = 5.0;

/// The avionics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suite {
    /// The aircraft it is configured for.
    pub aircraft: Aircraft,
    /// What the sensors gave last, with the standby's data where it stands in.
    pub sensed: Sensed,
    /// Quantities worked out from it.
    pub flight: FlightData,
    /// The pilot's selections.
    pub selections: Selections,
    /// The radios.
    pub radios: Radios,
    /// The navigation source.
    pub nav: Nav,
    /// The flight plan and its guidance.
    pub fms: Fms,
    /// Vertical navigation.
    pub vnav: Vnav,
    /// The flight director and autopilot.
    pub afcs: Afcs,
    /// The engine monitor.
    pub engine: EngineMonitor,
    /// Alerts, messages and sounds.
    pub alerts: Alerts,
    /// Terrain, obstacles and traffic.
    pub hazards: Hazards,
    /// The timers.
    pub timers: Timers,
    /// The reminder to change tanks.
    pub tanks: TankTimer,
    /// The logs of flights and tracks.
    pub logs: Logs,
    /// The waypoints the pilot is warned of coming near.
    pub proximity: Proximity,
    /// The display's own satellite receiver.
    pub receiver: Receiver,
    /// What the pilot has set up.
    pub settings: Settings,
    /// The load.
    pub load: Load,
    /// The checklists of the memory card, and what of them is ticked.
    pub checks: Checks,
    /// The nearest airport.
    pub nearest_airport: Option<NavPoint>,
    /// The glide.
    pub glide: Glide,
    /// What helps the crew to fly it when the engine has stopped.
    pub emergency_glide: EmergencyGlide,
    /// Altitudes that clear the ground.
    pub safe: SafeAltitudes,
    /// The health of the sensors.
    pub status: Status,
    /// What keeps this display and the standby on the same settings.
    pub cross_fill: CrossFills,
    /// The databases on the memory card.
    pub updates: Updates,
    advisories: Advisories,
    installed: Installed,
    since_around_s: f64,
    /// For how long there has been more carbon monoxide than each amount the crew is
    /// cautioned of, seconds.
    co_above_s: [f64; 4],
    /// When the audio panel last had no power, seconds after the avionics came on.
    audio_panel_dark_s: f64,
}

impl Suite {
    /// The avionics of `aircraft` as power is applied.
    #[must_use]
    pub fn new(aircraft: Aircraft) -> Self {
        Self {
            sensed: Sensed::default(),
            flight: FlightData::default(),
            selections: Selections::default(),
            radios: Radios::new(&aircraft),
            nav: Nav::default(),
            fms: Fms::fitted(aircraft.navigators),
            vnav: Vnav::default(),
            afcs: Afcs::of(&aircraft),
            engine: EngineMonitor::default(),
            alerts: Alerts::default(),
            hazards: Hazards::default(),
            timers: Timers::default(),
            tanks: TankTimer::default(),
            logs: Logs::default(),
            proximity: Proximity::default(),
            receiver: Receiver::default(),
            settings: Settings::first_in(&aircraft),
            load: Load::new(&aircraft.mass),
            checks: Checks::default(),
            nearest_airport: None,
            glide: Glide::default(),
            emergency_glide: EmergencyGlide::default(),
            safe: SafeAltitudes::default(),
            status: Status::default(),
            cross_fill: CrossFills::default(),
            updates: Updates::default(),
            advisories: Advisories::default(),
            installed: Installed::default(),
            since_around_s: AROUND_EVERY_S,
            co_above_s: [0.0; 4],
            audio_panel_dark_s: 0.0,
            aircraft,
        }
    }
}
