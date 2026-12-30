//! The standby instrument, or the standby display if the aircraft has one of its own.

use sim3x_avionics::navdata::NavDb;
use sim3x_stack::ToStandby;

use super::{Installation, Readings, place_of};
use crate::alignment::ALIGN_S;

impl Installation {
    /// What it measures now. It has a battery, so it does that on a dead bus too.
    pub(super) fn stand_by(&mut self, readings: &Readings<'_>, db: &dyn NavDb) -> ToStandby {
        // A unit of its own knows itself how far it has got with its level.
        let is_level = self.stack.standby().is_some() || self.standby_on_s >= ALIGN_S;
        let given = readings.sensors.standby.first().and_then(Option::as_ref);
        ToStandby {
            measured: given.and_then(|given| self.standby.step(given, is_level, db)),
            variation_deg: db.variation_deg(place_of(&readings.sensors)),
            nav: self.stack.standby_nav(&self.suite),
            wind: self.stack.standby_wind(&self.suite),
            power_is_down: readings.cockpit.standby_power_is_held,
            knob_is_down: readings.cockpit.standby_knob_is_held,
        }
    }

    /// Has it take over what the display asks of it.
    pub(super) fn cross_fill(&mut self) {
        let fill = self.suite.cross_fill;
        if let Some(inhg) = fill.baro.asked() {
            self.set_standby_baro(inhg);
        }
        let Some(unit) = self.stack.standby_mut() else {
            return;
        };
        if let Some(deg) = fill.heading.asked() {
            unit.hear_heading(deg);
        }
        if let Some(ft) = fill.altitude.asked() {
            unit.hear_altitude(ft);
        }
    }

    /// Turns its altimeter setting to `inhg` inches of mercury, as its own knob does.
    pub fn set_standby_baro(&mut self, inhg: f64) {
        match self.stack.standby_mut() {
            Some(unit) => unit.hear_setting(inhg),
            None => self.standby.set_baro(inhg),
        }
    }
}
