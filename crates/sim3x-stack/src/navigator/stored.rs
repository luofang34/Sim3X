//! The plans in the navigator's own memory.

use sim3x_avionics::suite::fms::{Catalog, FlightPlan};

/// These plans. The suite takes the plan that is flown from here, and the display has others in its
/// own memory.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Stored {
    plans: Catalog,
    /// The plan that was asked about last, and whether it can be stored.
    asked: Option<(FlightPlan, bool)>,
}

impl Stored {
    /// Those that were `plans` when the power went. The memory is a file that anything may have
    /// happened to.
    pub(crate) fn new(plans: Catalog) -> Self {
        Self {
            plans: plans.sound(),
            asked: None,
        }
    }

    pub(crate) const fn plans(&self) -> &Catalog {
        &self.plans
    }

    /// The same for who changes them.
    pub(crate) fn plans_mut(&mut self) -> &mut Catalog {
        self.asked = None;
        &mut self.plans
    }

    /// Whether `plan` can be stored now. The unit is told of it at every step, and to compare it
    /// with ninety-nine long ones takes longer than all else that the step does. So they are asked
    /// again only when it or one of them has changed.
    pub(crate) fn takes(&mut self, plan: &FlightPlan) -> bool {
        if let Some((asked, takes)) = &self.asked
            && asked == plan
        {
            return *takes;
        }
        let takes = self.plans.takes(plan).is_ok();
        self.asked = Some((plan.clone(), takes));
        takes
    }

    /// Where the plan is that was asked about last.
    #[cfg(test)]
    pub(crate) fn asked(&self) -> Option<*const sim3x_avionics::suite::fms::PlanLeg> {
        self.asked.as_ref().map(|(plan, _)| plan.legs.as_ptr())
    }
}
