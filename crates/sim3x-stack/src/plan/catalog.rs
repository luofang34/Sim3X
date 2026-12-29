//! The plans in the navigator's own memory. They are others than those in the memory of the display,
//! so they are kept beside the unit and not in the suite.

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::{NavDb, ProcedureKind};
use sim3x_avionics::refusal::{PlanRefusal, Refusal};
use sim3x_avionics::suite::fms::CatalogPlan;
use sim3x_navigator::{CatalogRequest, CatalogRow, StoredPlan};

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
        })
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
