//! The plans in the navigator's own memory. They are others than those in the memory of the display,
//! so they are kept beside the unit and not in the suite.

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::{NavDb, NavPoint, ProcedureKind};
use sim3x_avionics::refusal::{PlanRefusal, Refusal};
use sim3x_avionics::suite::fms::{
    Catalog as StoredPlans, CatalogPlan, FlightPlan, Navigation, NavigatorCommand, PlanCommand,
};
use sim3x_navigator::{CatalogRequest, CatalogRow, PlanRequest, StoredPlan, StoredRoute, Text};

use super::rows::Lines;
use super::{command, told};
use crate::Stack;
use crate::navigator::{Own, Stored};
use crate::stations::{cut, waypoint};

impl Stack {
    /// The navigator has these `plans` in its memory as it comes on: those that
    /// [`Self::stored_plans`] gave when it had power last, [beside](StoredPlans::beside) the
    /// waypoints of the crew. They follow what the `crew` has now. Nothing happens without the unit.
    pub fn remember_plans(&mut self, plans: StoredPlans, crew: &[NavPoint]) {
        if let Some(own) = &mut self.navigator {
            own.stored = Stored::new(plans);
            own.stored.plans_mut().follow(crew);
        }
    }

    /// The plans that the navigator keeps while it has no power. None without the unit.
    #[must_use]
    pub fn stored_plans(&self) -> Option<&StoredPlans> {
        self.navigator.as_ref().map(|own| own.stored.plans())
    }

    /// What the navigator is to be told of these plans, while it wants to know. None without the
    /// unit.
    #[must_use]
    pub fn catalog(&mut self, suite: &Suite) -> Option<sim3x_navigator::Catalog> {
        let own = self.navigator.as_mut()?;
        if !own.main.unit.looks_at_catalog() {
            return None;
        }
        let can_store = own.stored.takes(&suite.fms.navigator.flown.plan);
        let own = self.navigator.as_ref()?;
        let (unit, catalog) = (&own.main.unit, own.stored.plans());
        let from = unit.catalog_from();
        let mut plans = catalog.plans().iter().skip(from).map(row);
        Some(sim3x_navigator::Catalog {
            used: catalog.plans().len(),
            from,
            rows: core::array::from_fn(|_| plans.next()),
            newest: catalog.newest(),
            can_store,
            next: catalog.next(),
            listed: unit.lists().map(|number| listed(number, own, suite)),
        })
    }

    pub(super) fn stored_plan(&self, number: u32) -> Option<&FlightPlan> {
        self.stored_plans()?.plan(number).ok()
    }

    /// The plan on whose list the crew works at the navigator: the one that is `flown`, or the
    /// one of these that it changes. None if that one is new.
    pub(crate) fn worked_plan<'a>(&'a self, flown: &'a Navigation) -> Option<&'a FlightPlan> {
        match self.navigator()?.edits() {
            Some(number) => self.stored_plan(number),
            None => Some(&flown.plan),
        }
    }

    /// Does what the crew asks of the plan with this `number` (sec. 4.3.7.4). What is for a
    /// flight cannot be done to it.
    pub(super) fn change_stored(
        &mut self,
        number: u32,
        request: PlanRequest,
        suite: &Suite,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let nothing = FlightPlan::default();
        let plan = self.stored_plan(number).unwrap_or(&nothing);
        let now_s = self.reminds_by(suite.sensed.utc_s);
        let command = command(request, plan, (suite, now_s), db)?;
        let own = self.navigator.as_mut().ok_or(PlanRefusal::NavigatorOff)?;
        match command {
            Command::Navigator(NavigatorCommand::Plan(PlanCommand::Edit(edit))) => {
                own.stored.plans_mut().change(number, edit, db)
            }
            Command::Navigator(NavigatorCommand::Plan(PlanCommand::Load {
                airport,
                key,
                transition,
                activate: false,
            })) => {
                let chosen = (airport, key, transition);
                let flown = &suite.fms.navigator.flown;
                own.stored.plans_mut().load(number, chosen, flown, db)
            }
            _ => Err(Refusal::NoSuchPlan),
        }
    }

    /// Does what the crew asks of these plans.
    pub(super) fn work_catalog(
        &mut self,
        request: CatalogRequest,
        suite: &mut Suite,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let own = self.navigator.as_mut().ok_or(PlanRefusal::NavigatorOff)?;
        let catalog = own.stored.plans_mut();
        let (number, is_inverted) = match request {
            CatalogRequest::Store => return catalog.store(&suite.fms.navigator.flown.plan),
            CatalogRequest::Copy(number) => return catalog.copy(number),
            CatalogRequest::Delete(number) => return catalog.delete(number),
            CatalogRequest::DeleteAll => {
                catalog.clear();
                return Ok(());
            }
            CatalogRequest::Activate(number) => (number, false),
            CatalogRequest::Invert(number) => (number, true),
        };
        let plan = catalog.to_fly(number, is_inverted, db)?;
        suite.fly_at_navigator_with(plan, db, self)
    }
}

/// The plan with this `number`, of which the crew looks at the list. A new one is there only once it
/// has a waypoint.
fn listed(number: u32, own: &Own, suite: &Suite) -> StoredRoute {
    let nothing = FlightPlan::default();
    let mut plans = own.stored.plans().plans().iter();
    let kept = plans.find(|kept| kept.number() == number);
    let (unit, plan) = (&own.main.unit, kept.map_or(&nothing, CatalogPlan::plan));
    let lines = Lines::of(plan, unit.airway_rows());
    StoredRoute {
        number,
        name: kept.map_or(Text::EMPTY, |kept| cut(&kept.name())),
        plan: told(plan, (&lines, unit.stored_from()), &plan.listed(), suite),
    }
}

fn row(kept: &CatalogPlan) -> CatalogRow {
    let plan = kept.plan();
    CatalogRow {
        plan: StoredPlan {
            number: kept.number(),
            name: cut(&kept.name()),
        },
        ends: plan.ends().map(|end| end.and_then(waypoint)),
        can_invert: plan.legs.len() > 1 && plan.procedure(ProcedureKind::Approach).is_none(),
    }
}
