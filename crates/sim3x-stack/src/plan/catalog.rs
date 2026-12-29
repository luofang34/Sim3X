//! The plans in the navigator's own memory. They are others than those in the memory of the display,
//! so they are kept beside the unit and not in the suite.

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::{NavDb, ProcedureKind};
use sim3x_avionics::refusal::{PlanRefusal, Refusal};
use sim3x_avionics::suite::fms::{
    CatalogPlan, FlightPlan, Navigation, NavigatorCommand, PlanCommand,
};
use sim3x_navigator::{
    CatalogRequest, CatalogRow, Navigator, Plan, PlanRequest, StoredPlan, StoredRoute,
};

use super::rows::Lines;
use super::{command, told};
use crate::Stack;
use crate::stations::{cut, waypoint};

impl Stack {
    /// What the navigator is to be told of the plans in its memory, while it wants to know. None
    /// without the unit.
    #[must_use]
    pub fn catalog(&self, suite: &Suite) -> Option<sim3x_navigator::Catalog> {
        let own = self.navigator.as_ref()?;
        let (unit, catalog) = (&own.main.unit, &own.catalog);
        if !unit.looks_at_catalog() {
            return None;
        }
        let from = unit.catalog_from();
        let mut plans = catalog.plans().iter().skip(from).map(row);
        Some(sim3x_navigator::Catalog {
            used: catalog.plans().len(),
            from,
            rows: core::array::from_fn(|_| plans.next()),
            newest: catalog.newest(),
            can_store: catalog.takes(&suite.fms.navigator.flown.plan).is_ok(),
            next: catalog.next(),
            changed: unit.edits().map(|number| StoredRoute {
                number,
                plan: self.changed(number, unit, suite),
            }),
        })
    }

    /// The plan with this `number`, of which the crew looks at the list. A new one is there only
    /// once it has a waypoint.
    fn changed(&self, number: u32, unit: &Navigator, suite: &Suite) -> Plan {
        let nothing = FlightPlan::default();
        let plan = self.stored_plan(number).unwrap_or(&nothing);
        let lines = Lines::of(plan, unit.airway_rows());
        told(plan, (&lines, unit.stored_from()), &plan.listed(), suite)
    }

    fn stored_plan(&self, number: u32) -> Option<&FlightPlan> {
        self.navigator.as_ref()?.catalog.plan(number).ok()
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
        let command = command(request, plan, suite, db)?;
        let own = self.navigator.as_mut().ok_or(PlanRefusal::NavigatorOff)?;
        match command {
            Command::Navigator(NavigatorCommand::Plan(PlanCommand::Edit(edit))) => {
                own.catalog.change(number, edit, db)
            }
            Command::Navigator(NavigatorCommand::Plan(PlanCommand::Load {
                airport,
                key,
                transition,
                activate: false,
            })) => {
                let chosen = (airport, key, transition);
                let flown = &suite.fms.navigator.flown;
                own.catalog.load(number, chosen, flown, db)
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
        let catalog = &mut own.catalog;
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
