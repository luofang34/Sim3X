//! Thin adapter over [`avionics_servos::Protection`].

use avionics_afcs::demand::ServoDemand;
use avionics_servos::Protection as CoreProtection;
use sim3x_avionics::sensed::{Sensed, Yoke};
use sim3x_avionics::suite::afcs::EnvelopePush;

use crate::Gains;
use crate::law::{Stepper, core_seen, core_yoke};

/// The servos while envelope protection pushes against the pilot's hand.
#[derive(Debug, Clone, PartialEq)]
pub struct Protection {
    gains: Gains,
    limit: f64,
    core: Option<CoreProtection>,
    stepper: Stepper,
    last: Option<[f64; 2]>,
}

impl Protection {
    /// Servos that do not push yet.
    #[must_use]
    pub fn new(gains: Gains) -> Self {
        Self {
            gains,
            limit: 1.0,
            core: gains.checked(1.0).map(CoreProtection::new),
            stepper: Stepper::default(),
            last: None,
        }
    }

    /// The same, but never with more than the share `limit` of a control.
    #[must_use]
    pub fn limited(self, limit: f64) -> Self {
        Self {
            limit,
            core: self.gains.checked(limit).map(CoreProtection::new),
            ..self
        }
    }

    /// What is to be added to the ailerons and the elevator for `dt_s`, right and nose up
    /// positive, as the avionics that read `sensed` have `asked`.
    pub fn push(&mut self, asked: &EnvelopePush, sensed: &Sensed, dt_s: f64) -> Option<[f64; 2]> {
        let core = self.core.as_mut()?;
        let Some(count) = self.stepper.frame(dt_s) else {
            *self = Self::new(self.gains).limited(self.limit);
            return None;
        };
        if count == 0 {
            return self.last;
        }
        let demand = ServoDemand {
            power: true,
            push: *asked,
            ..ServoDemand::default()
        };
        let core_yoke = core_yoke(Yoke::default());
        self.last = self.stepper.run(count, |now, _| {
            core.push(&demand, &core_yoke, &core_seen(now, sensed))
        });
        if self.last.is_none() {
            self.stepper = Stepper::default();
        }
        self.last
    }
}
