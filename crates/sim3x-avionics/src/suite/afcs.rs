//! The autopilot of the display, which the shared core flies.

use core::time::Duration;

use avionics_base::command::{can, carry_out};
use avionics_base::step::Clock;
use avionics_base::time::Time;
use serde::{Deserialize, Serialize};

use crate::aircraft::Aircraft;

pub use avionics_afcs::answer::Answer;
pub use avionics_afcs::autopilot::{Autopilot, BANKED_IN_S, plan_bank_deg, plan_turn_deg};
pub use avionics_afcs::demand::{Commands, EnvelopePush, Push, ServoDemand, TrimDemand};
pub use avionics_afcs::inputs;
pub use avionics_afcs::installation;
pub use avionics_afcs::keys::{Event, Glide, Key as AfcsKey, Refusal};
pub use avionics_afcs::modes::{Lateral, Vertical, VerticalModes};
pub use avionics_afcs::shown::{
    Armed, Director, Disconnected, Flashing, Lost, Protection, Reference, ServoTest, SetBack,
    Shown, SpeedLimit, TrimShown,
};

use inputs::{Given, Inputs};

mod servos;
mod status;
#[cfg(test)]
mod tests;

pub use servos::{ServoCommands, share_of};
pub use status::{AutopilotStatus, YawDamperStatus};

/// The autopilot of one aircraft, and the time that it has come to.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Afcs {
    /// None in an aircraft that another one flies.
    autopilot: Option<Autopilot>,
    clock: Clock,
    now: Time,
}

impl Afcs {
    /// That of `aircraft` as its power comes on. With values that contradict each other there is
    /// none.
    #[must_use]
    pub fn of(aircraft: &Aircraft) -> Self {
        Self::begun(aircraft, Autopilot::new)
    }

    /// That of `aircraft` whose servos have passed their test.
    #[must_use]
    pub fn tested(aircraft: &Aircraft) -> Self {
        Self::begun(aircraft, Autopilot::tested)
    }

    fn begun(
        aircraft: &Aircraft,
        begin: impl FnOnce(installation::CheckedInstallation) -> Autopilot,
    ) -> Self {
        let mut of = aircraft.autopilot;
        of.ranges.airspeed_kt.step = aircraft.speed_unit.to_kt(1.0);
        let own = aircraft.has_own_autopilot().then_some(of);
        Self {
            autopilot: own.and_then(|of| of.checked().ok()).map(begin),
            ..Self::default()
        }
    }

    /// The instant that it has come to.
    pub(super) const fn now(&self) -> Time {
        self.now
    }

    /// Whether it has not been stepped yet.
    pub(super) fn is_new(&self) -> bool {
        self.clock == Clock::new()
    }

    /// The instant `dt_s` seconds on.
    pub(super) fn after(&self, dt_s: f64) -> Time {
        let later = Duration::try_from_secs_f64(dt_s).unwrap_or_default();
        self.now.after(later)
    }

    /// Flies on to `now`. None where no time has gone by, and without an autopilot.
    pub(super) fn step(&mut self, now: Time, inputs: &Inputs) -> Option<Answer> {
        let tick = self.clock.tick(now).ok()?;
        self.now = now;
        Some(self.autopilot.as_mut()?.step(&tick, inputs))
    }

    /// Whether `key` would do something.
    pub(super) fn would_take(&self, key: AfcsKey, inputs: &Inputs) -> bool {
        let now = self.now;
        let own = self.autopilot.as_ref();
        own.is_some_and(|own| can(own, &key, &Given { now, inputs }).is_ok())
    }

    /// Presses `key`.
    pub(super) fn press(&mut self, key: AfcsKey, inputs: &Inputs) -> Result<Answer, Refusal> {
        let now = self.now;
        let own = self.autopilot.as_mut().ok_or(Refusal::NotFitted)?;
        carry_out(own, &key, &Given { now, inputs })
    }

    /// Tells it what has happened. None without an autopilot.
    pub(super) fn tell(&mut self, event: Event, inputs: &Inputs) -> Option<Answer> {
        let now = self.now;
        Some(self.autopilot.as_mut()?.tell(event, &Given { now, inputs }))
    }
}

/// What the display and whoever listens read of it.
impl Afcs {
    /// All that is drawn of it.
    #[must_use]
    pub fn shown(&self) -> Shown {
        let own = self.autopilot.as_ref();
        own.map_or_else(Shown::default, Autopilot::shown)
    }

    /// What the servos are to do.
    #[must_use]
    pub fn demand(&self) -> ServoDemand {
        let own = self.autopilot.as_ref();
        own.map_or_else(ServoDemand::default, Autopilot::demand)
    }

    /// The director, while it is on.
    #[must_use]
    pub fn director(&self) -> Option<Director> {
        self.shown().director
    }

    /// Whether the autopilot is engaged.
    #[must_use]
    pub fn is_engaged(&self) -> bool {
        self.shown().is_engaged
    }

    /// The mode of the bank, while the director is on.
    #[must_use]
    pub fn lateral(&self) -> Option<Lateral> {
        self.director().map(|director| director.lateral)
    }

    /// The mode of the bank that waits for its course.
    #[must_use]
    pub fn lateral_armed(&self) -> Option<Lateral> {
        self.director().and_then(|director| director.lateral_armed)
    }

    /// The mode of the pitch, while the director is on.
    #[must_use]
    pub fn vertical(&self) -> Option<Vertical> {
        self.director().map(|director| director.vertical)
    }

    /// The modes of the pitch that wait.
    #[must_use]
    pub fn vertical_armed(&self) -> Armed {
        let armed = self.director().map(|director| director.vertical_armed);
        armed.unwrap_or_default()
    }

    /// What the mode of the pitch keeps.
    #[must_use]
    pub fn reference(&self) -> Option<Reference> {
        self.director().and_then(|director| director.reference)
    }

    /// The disconnection that the crew is told of.
    #[must_use]
    pub fn disconnected(&self) -> Option<Disconnected> {
        self.shown().disconnected
    }
}
