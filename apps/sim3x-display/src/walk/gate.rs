//! What a walk may ask of a simulator, and what puts it back.
//!
//! The rule is the other way round than a list of what is forbidden: only what is named here
//! passes, and each command of the avionics is named, so that a new one has to be thought of.

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, Select, Setting};
use sim3x_avionics::suite::selections::Selections;
use sim3x_avionics::suite::settings::Settings;

/// Whether a command goes to the simulator.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Passage {
    /// It goes, and this undoes it.
    Undone(Box<Command>),
    /// It stays, because it belongs to this part of the aircraft.
    Held(&'static str),
}

/// Whether `command` may go to the avionics `suite` of a simulator.
pub(super) fn passage(command: &Command, suite: &Suite) -> Passage {
    let part = match command {
        // Turning the log of the track on or off ends the track that is being written.
        Command::Set(Setting::Track(_)) => "track log",
        Command::Set(setting) => {
            let before = present(setting, &suite.settings);
            return Passage::Undone(Box::new(Command::Set(before)));
        }
        Command::Select(select) => {
            return undone(*select, suite).map_or(Passage::Held("selections"), |before| {
                Passage::Undone(Box::new(Command::Select(before)))
            });
        }
        Command::Nav(_) => "navigation source",
        Command::Radio(_) => "radios and transponder",
        Command::Plan(_) => "flight plans and waypoints",
        Command::Navigator(_) => "external navigator",
        Command::Vnav(_) => "vertical navigation",
        Command::Afcs(_) => "autopilot and trim",
        Command::EmergencyGlide(_) => "emergency glide",
        Command::Alert(_) => "alerts and messages",
        Command::Timer(_) => "timers",
        Command::Log(_) => "logs",
        Command::Proximity(_) => "proximity waypoints",
        Command::Gps(_) => "satellite receiver",
        Command::Engine(_) => "engine monitor and fuel",
        Command::Check(_) => "checklists",
        Command::Load(_) => "weight and balance",
        Command::MemoryFull(_) => "memory",
        Command::Databases(_) => "databases",
        Command::RestartDisplay => "restart",
        Command::Configure(_) => "configuration",
    };
    Passage::Held(part)
}

/// What undoes a selection of the parked aircraft. With the director or the autopilot on, a bug
/// would move the aircraft or its bars.
fn undone(select: Select, suite: &Suite) -> Option<Select> {
    if suite.afcs.is_engaged() || suite.afcs.director().is_some() || !suite.sensed.stands() {
        return None;
    }
    let now = &suite.selections;
    match select {
        Select::Heading(_) | Select::TurnHeading(_) | Select::HeadingToCurrent => {
            Some(Select::Heading(now.heading_deg))
        }
        // One that was never selected cannot be taken away again.
        Select::Altitude(_) | Select::TurnAltitude(_) | Select::AltitudeToCurrent => {
            now.altitude_ft.map(Select::Altitude)
        }
        Select::Baro(_) | Select::TurnBaro(_) | Select::BaroForField => {
            Some(Select::Baro(now.baro_inhg))
        }
        _ => None,
    }
}

/// The group of `settings` that `setting` replaces.
pub(super) fn present(setting: &Setting, settings: &Settings) -> Setting {
    let now = settings.clone();
    match setting {
        Setting::Units(_) => Setting::Units(now.units),
        Setting::Pfd(_) => Setting::Pfd(now.pfd),
        Setting::Display(_) => Setting::Display(now.display),
        Setting::Sound(_) => Setting::Sound(now.sound),
        Setting::Time(_) => Setting::Time(now.time),
        Setting::Position(_) => Setting::Position(now.position),
        Setting::Alarms(_) => Setting::Alarms(now.alarms),
        Setting::Engine(_) => Setting::Engine(now.engine),
        Setting::DataBar(_) => Setting::DataBar(now.data_bar),
        Setting::Map(_) => Setting::Map(now.map),
        Setting::Hazards(_) => Setting::Hazards(now.hazards),
        Setting::Info(_) => Setting::Info(now.info_fields),
        Setting::Track(_) => Setting::Track(now.track),
        Setting::Nearest(_) => Setting::Nearest(now.nearest),
    }
}

/// Every group of `settings` that a walk may change.
pub(super) fn changeable(settings: &Settings) -> Vec<Setting> {
    let now = settings.clone();
    vec![
        Setting::Units(now.units),
        Setting::Pfd(now.pfd),
        Setting::Display(now.display),
        Setting::Sound(now.sound),
        Setting::Time(now.time),
        Setting::Position(now.position),
        Setting::Alarms(now.alarms),
        Setting::Engine(now.engine),
        Setting::DataBar(now.data_bar),
        Setting::Map(now.map),
        Setting::Hazards(now.hazards),
        Setting::Info(now.info_fields),
        Setting::Nearest(now.nearest),
    ]
}

/// Whether the avionics have done `command`, whose selections were `before` it. Only what
/// passes the gate and what undoes it is asked about.
pub(super) fn is_done(command: &Command, before: Selections, suite: &Suite) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() < 0.005;
    let now = &suite.selections;
    match command {
        Command::Set(setting) => present(setting, &suite.settings) == *setting,
        Command::Select(Select::Heading(deg)) => near(now.heading_deg, *deg),
        Command::Select(Select::Altitude(ft)) => now.altitude_ft.is_some_and(|now| near(now, *ft)),
        Command::Select(Select::Baro(inhg)) => near(now.baro_inhg, *inhg),
        _ => suite.selections != before,
    }
}
