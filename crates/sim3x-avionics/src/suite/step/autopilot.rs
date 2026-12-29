//! The flight director and what it has let go of.

use crate::suite::Suite;
use crate::suite::afcs::Afcs;
use crate::suite::alerts::Sound;

impl Suite {
    /// Envelope protection would push now, were the aircraft beyond a limit.
    #[must_use]
    pub fn protection_watches(&self) -> bool {
        self.afcs.protection_watches(&self.situation())
    }

    pub(in crate::suite) fn fly(&mut self, dt_s: f64) {
        if !self.aircraft.has_own_autopilot() {
            return;
        }
        let mut afcs = self.afcs.clone();
        let selected = self.selections.selected_heading();
        let turn_left_deg = afcs.step(&self.situation(), selected, dt_s);
        if let Some(turn_deg) = turn_left_deg {
            self.selections.heading_turn_deg = turn_deg;
        }
        if afcs.engaged && !self.afcs.engaged && self.sensed.autopilot_speaks() {
            self.alerts.play(Sound::EngagingAutopilot);
        }
        self.go_on_with(afcs);
    }

    /// Takes the director as it now is, and tells aloud what has let go of the controls. One
    /// that flies nothing stays as it is.
    pub(in crate::suite) fn go_on_with(&mut self, afcs: Afcs) {
        if !self.aircraft.has_own_autopilot() {
            return;
        }
        if afcs.disconnect.is_some() && self.afcs.disconnect.is_none() {
            self.alerts.play(Sound::Disconnect);
        }
        if afcs.yaw_disconnect.is_some() && self.afcs.yaw_disconnect.is_none() {
            self.alerts.play(Sound::YawDamper);
        }
        let nears_limit = afcs.limit.is_some() && afcs.limit != self.afcs.limit;
        if nears_limit && self.sensed.autopilot_speaks() {
            self.alerts.play(Sound::Airspeed);
        }
        self.afcs = afcs;
    }
}
