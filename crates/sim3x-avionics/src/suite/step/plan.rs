//! The flight plan and its lines.

use alloc::vec::Vec;

use crate::suite::Suite;
use crate::suite::beside::Beside;
use crate::suite::fms::{Aboard, Navigation, PlanLines};

impl Suite {
    /// Goes on along the plan.
    pub(in crate::suite) fn follow_plan(&mut self, beside: &mut dyn Beside) {
        let steered = self.fms.source;
        let attitude = self.sensed.attitude;
        let aboard = Aboard::of(&self.flight, &self.aircraft.autopilot.banks, attitude);
        let on_approach = self.is_on_approach();
        self.fms.navigator.airport = self.nearest_airport.as_ref().map(|airport| airport.at);
        self.fms.step(&self.sensed, aboard, beside);
        self.show_missed(on_approach, beside);
        let aboard = Aboard::of(&self.flight, &self.aircraft.autopilot.banks, attitude);
        self.fms.keep_lines(self.flight.last_fix.as_ref(), aboard);
        if self.fms.source != steered {
            self.check_descent();
        }
    }

    /// The lines of the flight plan as they are drawn, for an aircraft that flies as this
    /// one does now.
    #[must_use]
    pub fn plan_lines(&self) -> PlanLines {
        self.lines_along(&self.fms)
    }

    /// Where in the plan that is `flown` the legs stand that are neither drawn nor flown.
    #[must_use]
    pub fn unflown_legs(&self, flown: &Navigation) -> Vec<usize> {
        let lines = self.lines_along(flown);
        let unflown = lines.iter().filter(|line| line.is_unflown);
        unflown.filter_map(|line| line.index).collect()
    }

    /// The lines of the plan that is `flown`, in the same way.
    #[must_use]
    pub fn lines_along(&self, flown: &Navigation) -> PlanLines {
        let attitude = self.sensed.attitude;
        let aboard = Aboard::of(&self.flight, &self.aircraft.autopilot.banks, attitude);
        flown.lines(self.flight.last_fix.as_ref(), aboard)
    }

    /// Has a plan that nobody flies here keep its lines for whoever draws it again and again, as
    /// those that are flown do.
    pub fn keep_lines_along(&self, plan: &mut Navigation) {
        let attitude = self.sensed.attitude;
        let aboard = Aboard::of(&self.flight, &self.aircraft.autopilot.banks, attitude);
        plan.keep_lines(self.flight.last_fix.as_ref(), aboard);
    }
}
