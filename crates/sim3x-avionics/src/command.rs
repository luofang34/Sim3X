//! What a pilot can ask the avionics to do. A display sends these; the suite does them.
//!
//! Each part has its commands in a file of its own. The order of the variants is the format
//! of the link.

mod alerts;
mod checklists;
mod radios;
mod selections;
mod settings;
mod source;
mod vertical;

use serde::{Deserialize, Serialize};

use crate::suite::afcs::AfcsKey;
use crate::suite::configuration::ConfigurationCommand;
use crate::suite::emergency_glide::GlideCommand;
use crate::suite::engine::EngineCommand;
use crate::suite::fms::{NavigatorCommand, PlanCommand};
use crate::suite::load::LoadCommand;
use crate::suite::logs::LogCommand;
use crate::suite::proximity::ProximityCommand;
use crate::suite::receiver::GpsCommand;
use crate::suite::timers::TimerCommand;
use crate::suite::updates::DatabaseCommand;

pub use alerts::AlertCommand;
pub use checklists::CheckCommand;
pub use radios::{AudioSwitch, RadioCommand, TunerId};
pub use selections::Select;
pub use settings::Setting;
pub use source::NavCommand;
pub use vertical::VnavCommand;

/// Something the pilot asks for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    /// Changes a selection.
    Select(Select),
    /// Changes the navigation source or a pointer.
    Nav(NavCommand),
    /// Works a radio.
    Radio(RadioCommand),
    /// Changes or flies the plan.
    Plan(PlanCommand),
    /// Something done at the external navigator's own controls.
    Navigator(NavigatorCommand),
    /// Works vertical navigation.
    Vnav(VnavCommand),
    /// Presses a key of the mode controller.
    Afcs(AfcsKey),
    /// Works the glide without the engine.
    EmergencyGlide(GlideCommand),
    /// Answers the alerts.
    Alert(AlertCommand),
    /// Works a timer.
    Timer(TimerCommand),
    /// Works the logs.
    Log(LogCommand),
    /// Works the proximity waypoints.
    Proximity(ProximityCommand),
    /// Works the satellite receiver.
    Gps(GpsCommand),
    /// Replaces settings.
    Set(Setting),
    /// Works the engine monitor.
    Engine(EngineCommand),
    /// Works the checklists.
    Check(CheckCommand),
    /// Enters the load.
    Load(LoadCommand),
    /// Whether what the unit remembers cannot be saved: the host that keeps it says so.
    MemoryFull(bool),
    /// Installs databases from the memory card.
    Databases(DatabaseCommand),
    /// Starts the display again: three of its keys pressed together.
    RestartDisplay,
    /// Works the configuration mode of the display.
    Configure(ConfigurationCommand),
}
