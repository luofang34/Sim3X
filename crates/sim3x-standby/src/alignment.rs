//! How it finds its level (sec. 1.3 and 1.4.1.1).

use crate::view::Horizon;
use crate::{Attitude, Limits};

/// How far it is with that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Alignment {
    /// The time that it has lain level since it came on, seconds.
    level_s: f64,
    /// The time that its attitude has been usable, seconds.
    usable_s: f64,
}

impl Alignment {
    /// That of a unit that comes on.
    pub(crate) const START: Self = Self {
        level_s: 0.0,
        usable_s: 0.0,
    };
    /// That of one that has been on for long.
    pub(crate) const DONE: Self = Self {
        level_s: f64::INFINITY,
        usable_s: f64::INFINITY,
    };

    /// What it shows of the attitude that it `measures`, `step_s` after the last time.
    pub(crate) fn step(
        &mut self,
        measures: Option<Attitude>,
        step_s: f64,
        limits: &Limits,
    ) -> Horizon {
        let Some(attitude) = measures else {
            // It has to settle again when they work again, but knows where down is (assumed).
            self.usable_s = 0.0;
            return Horizon::Failed;
        };
        let [bank, pitch] = limits.level_deg;
        if self.level_s < limits.levels_in_s {
            if attitude.roll_deg.abs() <= bank && attitude.pitch_deg.abs() <= pitch {
                self.level_s += step_s;
            }
            return Horizon::Levelling;
        }
        self.usable_s += step_s;
        if self.usable_s < limits.settles_in_s {
            Horizon::Settling(attitude)
        } else {
            Horizon::Steady(attitude)
        }
    }
}
