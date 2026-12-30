//! The supply of the display, and its start.

use serde::{Deserialize, Serialize};

use crate::command::{AlertCommand, CheckCommand, Command};
use crate::navdata::NavDb;
use crate::suite::Suite;
use crate::suite::afcs::AfcsKey;
use crate::suite::beside::Beside;
use crate::suite::configuration::Configuration;
use crate::suite::emergency_glide::GlideCommand;
use crate::suite::fms::{CardCommand, PlanCommand};
use crate::suite::updates::DatabaseCommand;

/// Seconds the display is dark while it starts.
const START_S: f64 = 25.0;

/// Whether the display works.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum DisplayPower {
    /// It does.
    #[default]
    On,
    /// It has no power.
    Off,
    /// It has power again, and is dark until it has started.
    Starting {
        /// Seconds it still takes.
        left_s: f64,
        /// It begins with its configuration mode then.
        configures: bool,
    },
    /// It shows its configuration mode and no flight. All else goes on as beside a dark one.
    Configuring(Configuration),
}

impl DisplayPower {
    /// Whether it shows the flight and answers the crew.
    #[must_use]
    pub const fn is_on(self) -> bool {
        matches!(self, Self::On)
    }

    /// Whether it shows nothing.
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Off | Self::Starting { .. })
    }

    /// What is set up in its configuration mode, while it shows that.
    #[must_use]
    pub const fn configuration(self) -> Option<Configuration> {
        match self {
            Self::Configuring(set_up) => Some(set_up),
            _ => None,
        }
    }

    const fn from_the_start() -> Self {
        Self::Starting {
            left_s: START_S,
            configures: false,
        }
    }
}

impl Suite {
    /// Follows the supply of the display for `dt_s`.
    pub(in crate::suite) fn power_display(
        &mut self,
        dt_s: f64,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) {
        let before = self.status.display;
        let now = self.display_after(before, dt_s);
        if before.is_on() && !now.is_on() {
            self.darken(now);
        } else if now.is_on() && !before.is_on() {
            self.light_up(db, beside);
        } else {
            self.status.display = now;
        }
    }

    fn display_after(&self, before: DisplayPower, dt_s: f64) -> DisplayPower {
        match before {
            _ if self.sensed.display_unpowered => DisplayPower::Off,
            DisplayPower::Off => DisplayPower::from_the_start(),
            DisplayPower::Starting { left_s, configures } if left_s > dt_s => {
                let left_s = left_s - dt_s;
                DisplayPower::Starting { left_s, configures }
            }
            DisplayPower::Starting {
                configures: true, ..
            } => DisplayPower::Configuring(self.configuration()),
            DisplayPower::Starting { .. } => DisplayPower::On,
            DisplayPower::On | DisplayPower::Configuring(_) => before,
        }
    }

    /// Starts the display again, as its three keys do.
    pub(in crate::suite) fn restart_display(&mut self) {
        self.darken(DisplayPower::from_the_start());
    }

    /// Has the display begin with its configuration mode: at once if it has started, else when it
    /// has.
    pub(in crate::suite) fn enter_configuration(&mut self) {
        match &mut self.status.display {
            DisplayPower::On => self.darken(DisplayPower::Configuring(self.configuration())),
            DisplayPower::Starting { configures, .. } => *configures = true,
            DisplayPower::Off | DisplayPower::Configuring(_) => {}
        }
    }

    /// What the display was doing with its card goes with it. So does the flight director, which
    /// the autopilot learns with its next step.
    fn darken(&mut self, display: DisplayPower) {
        self.status.display = display;
        self.fms.card.job = None;
        self.updates.break_off();
    }

    /// The display knows what it keeps without power. The other units have kept theirs.
    fn light_up(&mut self, db: &dyn NavDb, beside: &mut dyn Beside) {
        let mut suite = self.restarted();
        core::mem::swap(&mut suite.sensed, &mut self.sensed);
        core::mem::swap(&mut suite.radios, &mut self.radios);
        core::mem::swap(&mut suite.afcs, &mut self.afcs);
        // The servos flew on. Whether they protect the envelope is the display's to say, which
        // always starts with it.
        suite.press_afcs(AfcsKey::Protection(true)).ok();
        core::mem::swap(&mut suite.fms.navigator, &mut self.fms.navigator);
        // The external navigator leads the glide, and has put the plan of the crew aside.
        core::mem::swap(&mut suite.emergency_glide, &mut self.emergency_glide);
        core::mem::swap(&mut suite.glide, &mut self.glide);
        suite.updates.restart = self.updates.has_installed();
        *self = suite;
        self.look_up_plans_with(db, beside);
    }

    /// Whether `command` reaches the unit that does it. What the display does itself waits
    /// until it shows something again; the autopilot flies on without a director. What the
    /// host tells is no work for the display.
    pub(in crate::suite) const fn reaches(&self, command: &Command) -> bool {
        if self.status.display.is_on() {
            return true;
        }
        match command {
            Command::Radio(_)
            | Command::Navigator(_)
            | Command::MemoryFull(_)
            | Command::Alert(AlertCommand::Acknowledge)
            | Command::Check(CheckCommand::Card(_))
            | Command::EmergencyGlide(GlideCommand::Switch | GlideCommand::NavigatorKey) => true,
            Command::Configure(_) => !matches!(self.status.display, DisplayPower::Off),
            Command::RestartDisplay => matches!(self.status.display, DisplayPower::Configuring(_)),
            Command::Plan(PlanCommand::Card(told)) => matches!(
                told,
                CardCommand::Inserted(_)
                    | CardCommand::Removed
                    | CardCommand::Text(_)
                    | CardCommand::Written
                    | CardCommand::Failed
            ),
            Command::Databases(told) => matches!(
                told,
                DatabaseCommand::Slot(_) | DatabaseCommand::Copied(_) | DatabaseCommand::Ended(_)
            ),
            Command::Afcs(key) => matches!(
                key,
                AfcsKey::Autopilot
                    | AfcsKey::Altitude
                    | AfcsKey::Level
                    | AfcsKey::YawDamper
                    | AfcsKey::Disconnect
                    | AfcsKey::Acknowledge
            ),
            _ => false,
        }
    }
}
