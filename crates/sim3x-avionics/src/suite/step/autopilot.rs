//! The flight director and what it has let go of.

use crate::suite::Suite;
use crate::suite::afcs::{Afcs, Event, Shown};
use crate::suite::alerts::Sound;

impl Suite {
    pub(in crate::suite) fn fly(&mut self, dt_s: f64) {
        if self.afcs.is_new() && self.sensed.uptime_s >= self.servo_test_s() {
            // The servos had power before the display heard of them.
            self.afcs = Afcs::tested(&self.aircraft);
        }
        let now = self.afcs.after(dt_s);
        let inputs = self.inputs(now);
        let before = self.afcs.shown();
        let Some(answer) = self.afcs.step(now, &inputs) else {
            return;
        };
        if let Some(turn_deg) = answer.heading_turn_deg {
            self.selections.heading_turn_deg = turn_deg;
        }
        if self.afcs.is_engaged() && !before.is_engaged && self.sensed.autopilot_speaks() {
            self.alerts.play(Sound::EngagingAutopilot);
        }
        self.tell_what_let_go(&before);
    }

    /// How long the servos test themselves, seconds.
    const fn servo_test_s(&self) -> f64 {
        self.aircraft.autopilot.alerts.test.runs.as_secs_f64()
    }

    /// Tells the autopilot what has happened, and aloud what has let go of the controls by that.
    pub(in crate::suite) fn tell_autopilot(&mut self, event: Event) {
        let inputs = self.inputs(self.afcs.now());
        let before = self.afcs.shown();
        if self.afcs.tell(event, &inputs).is_some() {
            self.tell_what_let_go(&before);
        }
    }

    /// Tells aloud what has let go of the controls since `before`.
    pub(in crate::suite) fn tell_what_let_go(&mut self, before: &Shown) {
        let now = self.afcs.shown();
        // The tone comes from the display, so there is none for what a dark one has let go of.
        let went_dark =
            before.director.is_some() && now.director.is_none() && !self.status.display.is_on();
        if now.disconnected.is_some() && before.disconnected.is_none() && !went_dark {
            self.alerts.play(Sound::Disconnect);
        }
        if now.yaw_undamped.is_some() && before.yaw_undamped.is_none() {
            self.alerts.play(Sound::YawDamper);
        }
        let limit = now.speed.beyond;
        let nears_limit = limit.is_some() && limit != before.speed.beyond;
        if nears_limit && self.sensed.autopilot_speaks() {
            self.alerts.play(Sound::Airspeed);
        }
    }
}
