//! What the crew is alerted to and told.

use crate::suite::Suite;
use crate::suite::advisories::Progress;

impl Suite {
    /// The altitude alerter and the minimums.
    pub(in crate::suite) fn watch_heights(&mut self, dt_s: f64) {
        let sounds = self.settings.sound;
        let altitude = self.flight.altitude_ft;
        self.alerts
            .watch_altitude(altitude, self.selections.altitude_ft, sounds.altitude, dt_s);
        self.alerts
            .watch_minimums(altitude, self.selections.minimums_ft, sounds.minimums);
    }

    /// What the crew is told as the flight goes on. The tanks count `burnt_gal` in the step.
    pub(in crate::suite) fn advise(&mut self, dt_s: f64, burnt_gal: f64) {
        let progress = Progress {
            fix: self.sensed.gps.as_ref(),
            fms: &self.fms,
            variation_deg: self.flight.variation_deg,
            tanks_due: self.tanks.step(
                self.timers.flying,
                (dt_s, burnt_gal),
                &self.settings.alarms,
            ),
            flying: self.timers.flying,
            uptime_s: self.sensed.uptime_s,
        };
        self.advisories
            .step(&progress, &self.settings.alarms, &mut self.alerts);
    }

    /// Holds the alerts and the messages whose causes hold now, and lets the others go.
    pub(in crate::suite) fn hold_alerts(&mut self, dt_s: f64) {
        let mut causes = self.status.causes(
            &self.sensed,
            &self.aircraft.engine,
            self.afcs.shown().protection.is_on || !self.aircraft.has_own_autopilot(),
        );
        causes.extend(self.causes_of_units());
        self.alerts.hold(&causes);
        let messages = self.message_causes();
        self.alerts
            .hold_messages(&messages, self.sensed.uptime_s, dt_s);
    }
}
