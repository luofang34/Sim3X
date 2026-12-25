//! What the units tell that not every aircraft has.

#[cfg(test)]
mod tests;

use alloc::vec::Vec;

use crate::earth::wrap_180;

use super::Suite;
use super::afcs::plan_turn_deg;
use super::alerts::AlertLevel;
use super::nav::NavSource;

impl Suite {
    /// There is too much carbon monoxide in the cabin, and has been for too long.
    #[must_use]
    pub fn co_is_high(&self) -> bool {
        let detector = self.aircraft.fitted.co_detector;
        detector.zip(self.sensed.cabin).is_some_and(|(it, cabin)| {
            let mut cautions = it.cautions.iter().zip(self.co_above_s);
            cautions
                .any(|((ppm, minutes), above_s)| cabin.co_ppm > *ppm && above_s >= minutes * 60.0)
        })
    }

    /// Counts for how long the detector has measured too much. While it measures nothing, the
    /// times stand.
    pub(super) fn measure_cabin(&mut self, dt_s: f64) {
        let detector = self.aircraft.fitted.co_detector;
        let Some((detector, cabin)) = detector.zip(self.sensed.cabin) else {
            return;
        };
        for ((ppm, _), above_s) in detector.cautions.iter().zip(&mut self.co_above_s) {
            *above_s = if cabin.co_ppm > *ppm {
                *above_s + dt_s
            } else {
                0.0
            };
        }
    }

    /// The turn that follows the plan, as an error in heading, degrees, right positive: what
    /// GPS steering tells the autopilot. `None` while the needle follows something else and
    /// while the plan gives no guidance.
    #[must_use]
    pub fn gps_turn_deg(&self) -> Option<f64> {
        let followed = self.nav.source == NavSource::Gps;
        plan_turn_deg(&self.situation()).filter(|_| followed)
    }

    /// The error in heading an autopilot of another maker is told to take out, degrees, right
    /// positive. `None` without such an autopilot, and while the heading is not known.
    #[must_use]
    pub fn turn_command_deg(&self) -> Option<f64> {
        if self.aircraft.has_own_autopilot() {
            return None;
        }
        if self.selections.gps_steering {
            // Without guidance the wings are held level.
            return Some(self.gps_turn_deg().unwrap_or(0.0));
        }
        let heading = self.sensed.attitude?.heading_deg?;
        Some(wrap_180(self.selections.heading_deg - heading))
    }

    /// The crew alerts whose causes hold now.
    pub(super) fn causes_of_units(&self) -> Vec<(&'static str, AlertLevel)> {
        use AlertLevel::{Caution, Safe};
        let fitted = &self.aircraft.fitted;
        let co_silent = fitted.co_detector.is_some() && self.sensed.cabin.is_none();
        let lights_silent = fitted.lights_controller && !self.sensed.lights_controller;
        let gear_down = fitted.retractable_gear && self.sensed.gear_down;
        let causes = [
            ("GLIDE", Caution, self.emergency_glide.active.is_some()),
            ("CO LEVEL", Caution, self.co_is_high()),
            ("CO FAIL", Caution, co_silent),
            ("ECS FAIL", Caution, lights_silent),
            ("GEAR DOWN", Safe, gear_down),
        ];
        let holding = causes.into_iter().filter(|(_, _, holds)| *holds);
        holding.map(|(text, level, _)| (text, level)).collect()
    }
}
