//! Its battery (sec. 1 and 2.1.7).
//!
//! The unit lives on it until it is empty or the key is held. The guide knows one more end, a critical
//! fault of the battery (table 1-2), which is not in the unit. It tells of none for a bus that goes
//! dead on the ground.

use crate::Limits;

/// What its screen says of the battery.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatteryView {
    /// The charge, from empty at zero to full at one.
    pub charge: f64,
    /// The time until it is empty, seconds, once the unit has lived on it for long enough to say.
    pub left_s: Option<f64>,
    /// The bus is filling it.
    pub is_charging: bool,
}

/// The battery and how long the unit has lived on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Battery {
    charge: f64,
    on_it_for_s: f64,
    is_charging: bool,
}

impl Battery {
    /// One with this charge, from zero to one. What is no number is empty.
    pub(crate) const fn new(charge: f64) -> Self {
        Self {
            charge: charge.max(0.0).min(1.0),
            on_it_for_s: 0.0,
            is_charging: false,
        }
    }

    pub(crate) const fn charge(&self) -> f64 {
        self.charge
    }

    pub(crate) const fn has_charge(&self) -> bool {
        self.charge > 0.0
    }

    /// The bus fills it.
    pub(crate) fn fill(&mut self, step_s: f64, limits: &Limits) {
        self.charge = (self.charge + step_s / limits.charges_in_s).min(1.0);
        self.on_it_for_s = 0.0;
        self.is_charging = self.charge < 1.0;
    }

    /// The unit lives on it.
    pub(crate) fn drain(&mut self, step_s: f64, limits: &Limits) {
        self.charge = (self.charge - step_s / limits.lasts_s).max(0.0);
        self.on_it_for_s += step_s;
        self.is_charging = false;
    }

    /// Nothing takes from it and nothing fills it.
    pub(crate) const fn rest(&mut self) {
        self.on_it_for_s = 0.0;
        self.is_charging = false;
    }

    pub(crate) fn view(&self, limits: &Limits) -> BatteryView {
        let is_long_enough = self.on_it_for_s >= limits.estimates_after_s;
        BatteryView {
            charge: self.charge,
            left_s: is_long_enough.then_some(self.charge * limits.lasts_s),
            is_charging: self.is_charging,
        }
    }
}
