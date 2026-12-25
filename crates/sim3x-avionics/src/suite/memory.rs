//! What the unit remembers while it has no power.

#[cfg(test)]
mod tests;

use alloc::format;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use super::Suite;
use super::engine::EngineLog;
use super::fms::{Fms, PlanMemory};
use super::load::Load;
use super::logs::Logs;
use super::proximity::Proximity;
use super::radios::Radios;
use super::settings::{DisplaySetup, FuelUsedReset, GMeterView, Settings};
use super::tanks::TankTimer;
use crate::aircraft::Aircraft;
use crate::navdata::NavDb;

/// The words for lost memory. The guide of the display has none; these are the external
/// navigator's.
const LOST: &str = "Data Lost - Pilot stored data was lost";

/// What survives without power: the host keeps it, in whatever form it likes.
///
/// A part that the host can no longer read is none, and starts as new; the others stay. The
/// crew is told which.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Memory {
    /// What the pilot has set up.
    pub settings: Option<Settings>,
    /// The flight plans and the waypoints.
    pub plans: Option<PlanMemory>,
    /// The radios.
    pub radios: Option<Radios>,
    /// The load.
    pub load: Option<Load>,
    /// The fuel and the meters.
    pub engine: Option<EngineLog>,
    /// What the reminder to change tanks has counted.
    pub tanks: Option<TankTimer>,
    /// The flights and the tracks.
    pub logs: Option<Logs>,
    /// The waypoints with circles round them.
    pub proximity: Option<Proximity>,
    /// Messages about vertical navigation are given.
    pub vertical_messages: Option<bool>,
}

impl Memory {
    /// What of it is lost, in words for the crew; nothing of a memory that is whole.
    #[must_use]
    pub fn lost(&self) -> Vec<&'static str> {
        // Taken apart, so that no part can be added and forgotten here.
        let Self {
            settings,
            plans,
            radios,
            load,
            engine,
            tanks,
            logs,
            proximity,
            vertical_messages,
        } = self;
        let none = PlanMemory::default();
        let planned = plans.as_ref().unwrap_or(&none).there();
        let set_up = settings.is_some() && vertical_messages.is_some();
        [
            ("flight plans", planned.plans),
            ("waypoints", planned.waypoints && proximity.is_some()),
            ("settings", planned.choices && set_up),
            ("radios", radios.is_some()),
            ("fuel and hours", engine.is_some() && tanks.is_some()),
            ("weight and balance", load.is_some()),
            ("logs", logs.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, there)| (!there).then_some(name))
        .collect()
    }
}

impl Suite {
    /// What is to be kept should the power go now.
    #[must_use]
    pub fn memory(&self) -> Memory {
        let on_ground = !self.timers.flying;
        let landed = self.sensed.gps.filter(|_| on_ground).map(|fix| fix.at);
        Memory {
            settings: Some(self.settings.clone()),
            plans: Some(self.fms.memory(landed)),
            radios: Some(self.radios.clone()),
            load: Some(self.load.clone()),
            engine: Some(self.engine.log()),
            tanks: Some(self.tanks),
            logs: Some(self.logs.clone()),
            proximity: Some(self.proximity.clone()),
            vertical_messages: Some(self.vnav.messages),
        }
    }

    /// The avionics of `aircraft` as power is applied again, with what was kept.
    ///
    /// The flight plans are as they were. Their procedures are of the database they were last
    /// flown with: [`look_up_plans`](Self::look_up_plans) has to follow, once it is known which
    /// database is in force.
    #[must_use]
    pub fn remembering(aircraft: Aircraft, memory: Memory) -> Self {
        let mut suite = Self::new(aircraft);
        let lost = memory.lost();
        let plans = memory.plans.unwrap_or_default();
        suite.fms = Fms::remembering(suite.aircraft.navigators, plans);
        if let Some(settings) = memory.settings {
            suite.settings = started(settings);
        }
        if let Some(radios) = memory.radios {
            let mode = suite.radios.transponder.mode;
            suite.radios = Radios {
                transponder: radios.transponder.restarted(mode),
                wireless: radios.wireless.restarted(),
                ..radios
            };
        }
        let stations = suite.load.stations_lb.len();
        let load = memory.load;
        if let Some(load) = load.filter(|load| load.stations_lb.len() == stations) {
            suite.load = load;
        }
        if let Some(engine) = memory.engine.filter(EngineLog::is_sound) {
            suite.engine.restore(&engine);
        }
        suite.tanks = memory.tanks.unwrap_or_default().sound();
        if suite.settings.engine.fuel_used_reset == FuelUsedReset::Auto {
            suite.tanks.used_gal = 0.0;
        }
        suite.logs = memory.logs.unwrap_or_default().sound();
        suite.proximity = memory.proximity.unwrap_or_default().sound();
        if let Some(messages) = memory.vertical_messages {
            suite.vnav.messages = messages;
        }
        if !lost.is_empty() {
            let names = lost.join(", ");
            let told = format!("{LOST}: {names}. Recheck settings.");
            suite.alerts.tell(told, 0.0);
        }
        suite
    }

    /// These avionics after their power has gone and come back at once. If the crew has not
    /// read yet that memory was [lost](Memory::lost), it is told again: what is kept now is
    /// whole.
    #[must_use]
    pub fn restarted(&self) -> Self {
        let mut suite = Self::remembering(self.aircraft.clone(), self.memory());
        let mut unread = self.alerts.messages.iter().filter(|message| !message.seen);
        if let Some(message) = unread.find(|message| message.text.starts_with(LOST)) {
            suite.alerts.tell(message.text.clone(), 0.0);
        }
        suite
    }

    /// Takes the procedures of the flight plans as `db` has them, and tells the crew when one
    /// is no longer in it. With a database that is not in force on the day of the flight this
    /// would throw away what the crew has planned, and the memory would keep it so.
    pub fn look_up_plans(&mut self, db: &dyn NavDb) {
        if self.fms.look_up_again(db) {
            let told = "Procedures not in the database were taken out of flight plans";
            self.alerts.tell(told, self.sensed.uptime_s);
        }
    }
}

/// The settings a unit starts with: the light, the traffic alerts and the common altimeter
/// setting are as when it was new, whatever they were, and the accelerometer has given the
/// compass its place back.
fn started(kept: Settings) -> Settings {
    let mut settings = kept;
    settings.display.backlight = DisplaySetup::default().backlight;
    settings.hazards.traffic.alerts = true;
    settings.pfd.baro_sync = true;
    if settings.pfd.g_meter == GMeterView::On {
        settings.pfd.g_meter = GMeterView::Auto;
    }
    settings
}
