//! The sensors and the instruments beside the display.

use crate::sensed::{Navigator, Sensed};
use crate::suite::{Suite, receiver};

impl Suite {
    /// Takes what the sensors give now, without what is not valid or not fitted.
    pub(in crate::suite) fn take_sensed(&mut self, sensed: Sensed) {
        self.sensed = sensed;
        self.sensed.discard_invalid();
        receiver::without_height(&mut self.sensed);
        self.aircraft.engine.keep_fitted(&mut self.sensed.engine);
        if !self.aircraft.fitted.incidence_probe {
            let standby = self.sensed.standby.as_mut();
            let standby = standby.and_then(|standby| standby.air.as_mut());
            for air in self.sensed.air.iter_mut().chain(standby) {
                air.aoa = None;
            }
        }
        if !self.aircraft.navigators.external {
            // The transponder then has a receiver of its own, which finds what this one does.
            self.sensed.navigator = Navigator {
                fix: self.sensed.gps,
                ..Navigator::default()
            };
        }
    }

    /// Keeps the altimeter and that of the standby on one setting.
    pub(in crate::suite) fn share_baro(&mut self, dt_s: f64) {
        let standby = self.sensed.standby.and_then(|standby| standby.baro_inhg);
        let ours = self.selections.baro_inhg;
        let taken = self
            .baro_sync
            .step(self.settings.pfd.baro_sync, ours, standby, dt_s);
        if let Some(inhg) = taken {
            self.selections.set_baro(inhg);
        }
    }
}
