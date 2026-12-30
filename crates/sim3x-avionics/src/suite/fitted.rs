//! What the units tell that not every aircraft has.

#[cfg(test)]
mod tests;

use alloc::vec::Vec;

use crate::earth::wrap_180;

use super::Suite;
use super::afcs::inputs::Given;
use super::afcs::plan_turn_deg;
use super::alerts::AlertLevel;
use super::fms::PlanSource;
use super::nav::{NAVIGATOR_RECEIVER, NavSource};

/// How far the altitude may be off the elevation of the field before the crew is reminded to
/// set the altimeter, feet.
const UNSET_FT: f64 = 100.0;

impl Suite {
    /// The aircraft stands on a field whose elevation the altimeter does not show. Without a
    /// field, or without an altitude, there is nothing to compare.
    fn altimeter_is_unset(&self) -> bool {
        let field = self.nearest_airport.as_ref();
        let field = field.and_then(|airport| airport.elevation_ft);
        let shown = self.sensed.on_ground.then_some(self.flight.altitude_ft);
        let both = field.zip(shown.flatten());
        both.is_some_and(|(field, shown)| (shown - field).abs() > UNSET_FT)
    }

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

    /// What the course needle follows of the external navigator: its plan, its receiver, or
    /// neither. The key of that unit changes between the two and leaves a needle alone that
    /// follows another one (190-02472-00 Rev. G, "Changing the Navigation Source").
    #[must_use]
    pub fn navigator_needle(&self) -> Option<NavSource> {
        let leads = self.fms.source == PlanSource::Navigator;
        let source = self.nav.source;
        (leads && [NavSource::Gps, NAVIGATOR_RECEIVER].contains(&source)).then_some(source)
    }

    /// The turn that follows the plan, as an error in heading, degrees, right positive: what
    /// GPS steering tells the autopilot. `None` while the needle follows something else and
    /// while the plan gives no guidance.
    #[must_use]
    pub fn gps_turn_deg(&self) -> Option<f64> {
        let followed = self.nav.source == NavSource::Gps;
        let now = self.afcs.now();
        let inputs = &self.inputs(now);
        // The plan is followed by the same rule for an autopilot of another maker.
        let of = self.aircraft.autopilot.checked().ok()?;
        plan_turn_deg(&Given { now, inputs }, &of).filter(|_| followed)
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
        use AlertLevel::{Advisory, Caution, Safe};
        let fitted = &self.aircraft.fitted;
        let co_silent = fitted.co_detector.is_some() && self.sensed.cabin.is_none();
        let lights_silent = fitted.lights_controller && !self.sensed.lights_controller;
        // The standby measures no angle of attack: it goes with the air data of the primary.
        let angle = self.sensed.air.and_then(|air| air.aoa);
        let probe_silent = fitted.incidence_probe && angle.is_none();
        let gear_down = fitted.retractable_gear && self.sensed.gear_down;
        let baro_unset = fitted.baro_reminder && self.altimeter_is_unset();
        let causes = [
            ("GLIDE", Caution, self.emergency_glide.active.is_some()),
            ("CO LEVEL", Caution, self.co_is_high()),
            ("CO FAIL", Caution, co_silent),
            ("ECS FAIL", Caution, lights_silent),
            ("AOA FAIL", Caution, probe_silent),
            ("GEAR DOWN", Safe, gear_down),
            ("SET BARO", Advisory, baro_unset),
        ];
        let holding = causes.into_iter().filter(|(_, _, holds)| *holds);
        holding.map(|(text, level, _)| (text, level)).collect()
    }
}
