//! One step of the avionics: which part works after which.
//!
//! Each part has what it does in a step in a file of its own; here is their order, the whole
//! of it.

mod alerts;
mod around;
mod autopilot;
mod engine;
mod hazards;
mod logs;
mod plan;
mod sensors;
mod situation;
mod source;
mod timers;
mod vertical;

use crate::navdata::NavDb;
use crate::sensed::Sensed;
use crate::step::Tick;
use crate::time::STEP;

use super::Suite;
use super::beside::{Beside, BuiltIn};

/// Longest step the laws and the timers are run over, seconds. More time than this between
/// two steps is an interruption, not a flight.
const LONGEST_STEP_S: f64 = 1.0;

impl Suite {
    /// Takes new sensor data `dt_s` after the last and works everything out again.
    pub fn step(&mut self, sensed: Sensed, dt_s: f64, db: &dyn NavDb) {
        self.step_with(sensed, dt_s, db, &mut BuiltIn);
    }

    /// [Steps](Self::step) by the host's one clock. The first tick goes on by one [`STEP`]:
    /// nobody knows what was before it.
    pub fn tick(&mut self, sensed: Sensed, tick: &Tick, db: &dyn NavDb) {
        self.tick_with(sensed, tick, db, &mut BuiltIn);
    }

    /// [Steps](Self::tick) by the host's one clock with the units [beside](Self::step_with) the
    /// display.
    pub fn tick_with(
        &mut self,
        sensed: Sensed,
        tick: &Tick,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) {
        let gone_by = tick.since_last().unwrap_or(STEP);
        self.step_with(sensed, gone_by.as_secs_f64(), db, beside);
    }

    /// [Steps](Self::step) with units that are not the suite's own: `beside` is asked for what
    /// the display hears from them, and to tune the radio where a glide loses its airport.
    pub fn step_with(
        &mut self,
        sensed: Sensed,
        dt_s: f64,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) {
        let dt_s = if dt_s.is_finite() {
            dt_s.clamp(0.0, LONGEST_STEP_S)
        } else {
            0.0
        };
        self.take_sensed(sensed);
        self.power_display(dt_s, db, beside);
        self.receiver.step(&self.sensed);
        self.fms.navigator.lend_position(&mut self.sensed);
        self.status.stand_in(&mut self.sensed, dt_s);
        self.look_around(dt_s, db);
        self.cross_fill(dt_s);
        self.flight
            .step(&self.sensed, self.selections.baro_inhg, dt_s);
        let panel = self.aircraft.fitted.audio_panel;
        self.radios.step(&mut self.sensed, panel, dt_s, beside);
        self.watch_audio_panel();
        self.nav.range(&self.sensed, db);
        self.navigate_with(Some(db), beside);
        self.nav.measure(&self.sensed, db);
        self.go_on_gliding(dt_s, db, beside);
        self.fly(dt_s);
        let burnt_gal = self.run_engine(dt_s);
        self.keep_time(dt_s);
        self.keep_logs(dt_s);
        self.measure_cabin(dt_s);
        self.watch_heights(dt_s);
        self.watch_surroundings(dt_s, db);
        self.advise(dt_s, burnt_gal);
        self.hold_alerts(dt_s);
    }

    /// Works what a command has changed into the guidance.
    pub(in crate::suite) fn navigate(&mut self, beside: &mut dyn Beside) {
        self.navigate_with(None, beside);
    }

    fn navigate_with(&mut self, db: Option<&dyn NavDb>, beside: &mut dyn Beside) {
        self.follow_plan(beside);
        self.follow_descent();
        self.follow_source(db);
    }
}
