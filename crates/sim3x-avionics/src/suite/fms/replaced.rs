//! What the navigators fly before the crew is led another way for a while.

use serde::{Deserialize, Serialize};

use crate::navdata::NavDb;

use super::memory::KeptPlan;
use super::sharing::Apart;
use super::{Fms, Steering};

/// The plan of the external navigator with the leg that was flown, and which of the two
/// navigators steered. It is as much as the units keep without power: a course that was held
/// through a point is not in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Replaced {
    navigator: KeptPlan,
    steering: Steering,
    apart: Apart,
}

impl Fms {
    /// What is flown now, to be given back later.
    pub(in crate::suite) fn flown_now(&self) -> Replaced {
        let flown = &self.navigator.flown;
        Replaced {
            navigator: KeptPlan {
                plan: flown.plan.clone(),
                leg: flown.leg.clone(),
            },
            steering: self.steering,
            apart: self.apart,
        }
    }

    /// Has both navigators fly again what they flew. The display's own plan was not touched
    /// and is not taken from the other.
    pub(in crate::suite) fn give_back(&mut self, replaced: Replaced, db: &dyn NavDb) {
        let KeptPlan { plan, leg } = replaced.navigator;
        let mut flown = self.navigator.flown.emptied();
        (flown.plan, flown.leg) = (plan, leg);
        flown.final_path = flown.final_path_from(db);
        self.navigator.flown = flown;
        self.steering = replaced.steering;
        self.apart = replaced.apart;
    }

    /// Has the external navigator fly straight from where it is to the point it flies to. The
    /// crew has chosen nothing new: the point is not one more among the recent ones.
    pub(in crate::suite) fn fly_straight_on(&mut self) {
        let here = self.navigator.here(0.0).at;
        let to = self.navigator.flown.leg.as_ref().map(|leg| leg.to.clone());
        if let Some((to, here)) = to.zip(here) {
            self.navigator.flown.fly_direct(to, None, here);
        }
    }

    /// Holds the full scale of the external navigator's needle at `nm`.
    pub(in crate::suite) const fn hold_scale(&mut self, nm: f64) {
        self.navigator.flown.scale_nm = Some(nm);
    }

    /// Lets the phase of flight set the scale again, also where the display has taken over
    /// what the external navigator flew.
    pub(in crate::suite) const fn release_scale(&mut self) {
        self.navigator.flown.scale_nm = None;
        self.own.scale_nm = None;
    }
}
