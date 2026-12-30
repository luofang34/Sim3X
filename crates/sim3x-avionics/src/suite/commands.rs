//! Doing what the pilots ask for.
//!
//! A command is done whole or refused whole: a refused one changes nothing but the message
//! that says why. What the command changed is worked into the guidance at once, so the next
//! command finds it, however soon it comes.

mod alerts;
mod autopilot;
mod logs;
mod plan;
mod radios;
mod selections;
mod settings;
mod source;
mod vertical;

use crate::command::{Command, Select};
use crate::navdata::NavDb;
use crate::refusal::Refusal;

use super::Suite;
use super::beside::{Beside, BuiltIn};
use super::fms::FlightPlan;
use super::messages::Notice;

/// `value`, if it is a number at all: a command may come over a network.
fn number(value: f64) -> Result<f64, Refusal> {
    value
        .is_finite()
        .then_some(value)
        .ok_or(Refusal::ValueOutOfRange)
}

impl Suite {
    /// Does `command`.
    ///
    /// # Errors
    ///
    /// Returns why it was refused. The crew is told too, and nothing else has changed.
    pub fn command(&mut self, command: Command, db: &dyn NavDb) -> Result<(), Refusal> {
        self.command_with(command, db, &mut BuiltIn)
    }

    /// Does [`command`](Self::command) with units that are not the suite's own: `beside` is asked
    /// to do what a radio or the transponder has to.
    ///
    /// # Errors
    ///
    /// Returns why it was refused, by the display or by the unit.
    pub fn command_with(
        &mut self,
        command: Command,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        let steers = matches!(
            command,
            Command::Select(Select::Course(_) | Select::TurnCourse(_) | Select::CentreCourse)
                | Command::Nav(_)
                | Command::Plan(_)
                | Command::Navigator(_)
                | Command::Vnav(_)
        );
        let asked = command.clone();
        let done = self.act(command, db, beside);
        if steers || done.is_err() {
            let notice = done.err().and_then(|refusal| Notice::of(refusal, &asked));
            self.go_on_after(done, notice, beside);
        }
        self.nav.measure(&self.sensed, db);
        done
    }

    /// Has the external navigator fly `plan`, which its crew has chosen from the
    /// [list](super::fms::Catalog) in its own memory, with units that are not the suite's own.
    ///
    /// # Errors
    ///
    /// Returns why it was refused. The crew is told too, and nothing else has changed.
    pub fn fly_at_navigator_with(
        &mut self,
        plan: FlightPlan,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        let done = self.fly_at_navigator(plan, db, beside);
        self.go_on_after(done, None, beside);
        self.nav.measure(&self.sensed, db);
        done
    }

    /// Works a change to what is flown into the guidance, or tells the crew why there is none,
    /// in the words of `notice` if it has some.
    fn go_on_after(
        &mut self,
        done: Result<(), Refusal>,
        notice: Option<Notice>,
        beside: &mut dyn Beside,
    ) {
        match done {
            Ok(()) => self.navigate(beside),
            Err(refusal) => {
                if let Some(message) = notice.map(Notice::text).or(refusal.message()) {
                    self.alerts.tell(message, self.sensed.uptime_s);
                }
            }
        }
    }

    fn act(
        &mut self,
        command: Command,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if !self.reaches(&command) {
            return Err(Refusal::UnitSilent);
        }
        match command {
            Command::Select(select) => return self.select(select, db, beside),
            Command::Nav(nav) => return self.command_nav(nav, db, beside),
            Command::Radio(radio) => return self.command_radio(radio, beside),
            Command::Plan(plan) => return self.command_plan(plan, db, beside),
            Command::Navigator(navigator) => return self.command_navigator(navigator, db, beside),
            Command::Afcs(key) => return self.press(key, db, beside),
            Command::EmergencyGlide(glide) => return self.command_glide(glide, db, beside),
            Command::Check(check) => return self.check(check),
            Command::Load(load) => return self.load.command(load),
            Command::Databases(databases) => return self.updates.command(databases),
            Command::Log(log) => return self.command_log(log),
            Command::Proximity(proximity) => return self.proximity.command(proximity),
            Command::Gps(gps) => return self.receiver.command(gps),
            Command::Vnav(vnav) => return self.command_vnav(vnav),
            Command::Engine(engine) => return self.engine.command(engine, &self.aircraft),
            Command::Alert(alert) => self.command_alert(alert),
            Command::Timer(timer) => self.timers.command(timer),
            Command::Set(setting) => return self.set(setting),
            Command::MemoryFull(full) => self.status.memory_full = full,
            Command::RestartDisplay => self.restart_display(),
            Command::Configure(configure) => return self.configure(configure),
        }
        Ok(())
    }
}
