//! The sensors and the instruments beside the display.

use libm::round;

use crate::earth::wrap_180;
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

    /// Keeps the altimeter setting, the selected heading and the selected altitude the same here
    /// and on the standby.
    pub(in crate::suite) fn cross_fill(&mut self, dt_s: f64) {
        let Self {
            cross_fill,
            selections,
            settings,
            ..
        } = self;
        let standby = self.sensed.standby.unwrap_or_default();
        let baro = standby.baro_inhg.filter(|_| settings.pfd.baro_sync);
        let ours = Some(selections.baro_inhg);
        if let Some(inhg) = cross_fill.baro.step(ours, baro.map(Some), dt_s) {
            selections.set_baro(inhg);
        }
        let heading = standby.bugs.map(|bugs| bugs.heading_deg);
        let ours = selections.heading_deg;
        if let Some(deg) = cross_fill.heading.step(Some(ours), heading, dt_s) {
            // The turn is flown the way the bug went.
            selections.turn_heading(round(wrap_180(deg - ours)) as i32);
        }
        let altitude = standby.bugs.map(|bugs| bugs.altitude_ft);
        let ours = selections.altitude_ft;
        if let Some(ft) = cross_fill.altitude.step(ours, altitude, dt_s) {
            selections.set_altitude(ft);
        }
    }
}
