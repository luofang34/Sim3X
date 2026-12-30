//! The crew's answers to the alerts.

use crate::command::AlertCommand;
use crate::suite::Suite;
use crate::suite::afcs::AfcsKey;

impl Suite {
    pub(in crate::suite) fn command_alert(&mut self, alert: AlertCommand) {
        match alert {
            AlertCommand::Acknowledge => {
                self.alerts.acknowledge();
                self.press_afcs(AfcsKey::Acknowledge).ok();
            }
            AlertCommand::SeeMessages => self.alerts.see_messages(),
            AlertCommand::SilenceTerrain => {
                self.hazards.silence_terrain();
            }
            AlertCommand::SilenceTraffic => {
                self.hazards.traffic_silenced = self.hazards.traffic_alert().is_some();
            }
        }
    }
}
