//! Changes to the flight plan and at the external navigator.

use crate::navdata::NavDb;
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::Suite;
use crate::suite::beside::Beside;
use crate::suite::emergency_glide::Ending;
use crate::suite::fms::{FlightPlan, Fms, Here, NavigatorCommand, PlanCommand};
use crate::suite::messages::Notice;
use crate::suite::nav::NavSource;

impl Suite {
    pub(in crate::suite) fn here(&self) -> Here {
        Here {
            at: self.sensed.gps.map(|fix| fix.at),
            variation_deg: self.flight.variation_deg,
        }
    }

    /// Changes a copy of the plan, which is kept if all of it could be done.
    pub(in crate::suite) fn command_plan(
        &mut self,
        plan: PlanCommand,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        self.may_change_plan(&plan)?;
        let direct = matches!(plan, PlanCommand::DirectTo(..));
        let long = matches!(&plan, PlanCommand::Receive(plan) if plan.is_too_long());
        let mut fms = self.fms.clone();
        fms.command(plan, self.here(), db, beside)?;
        let transferred = fms.card.has_transferred_since(&self.fms.card);
        let long = long || fms.card.has_cut_since(&self.fms.card);
        self.go_on_along(fms, beside);
        if transferred {
            let told = Notice::TransferComplete.text();
            self.alerts.tell(told, self.sensed.uptime_s);
        }
        if long {
            let told = Notice::RouteTruncated.text();
            self.alerts.tell(told, self.sensed.uptime_s);
        }
        if direct {
            self.end_glide(Ending::ElsewhereBound, db, beside);
        }
        Ok(())
    }

    pub(in crate::suite) fn command_navigator(
        &mut self,
        command: NavigatorCommand,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if !self.aircraft.navigators.external {
            return Err(PlanRefusal::NavigatorOff.into());
        }
        if let NavigatorCommand::Plan(plan) = &command {
            self.may_change_plan(plan)?;
        }
        let direct = matches!(command, NavigatorCommand::Plan(PlanCommand::DirectTo(..)));
        if let NavigatorCommand::Plan(PlanCommand::DirectTo(point, _)) = &command
            && self.glides_on_to(point, db, beside)
        {
            return Ok(());
        }
        let mut fms = self.fms.clone();
        fms.command_navigator(command, self.flight.variation_deg, db, beside)?;
        self.go_on_along(fms, beside);
        if direct {
            self.end_glide(Ending::ElsewhereBound, db, beside);
        }
        Ok(())
    }

    pub(in crate::suite) fn fly_at_navigator(
        &mut self,
        plan: FlightPlan,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if !self.aircraft.navigators.external {
            return Err(PlanRefusal::NavigatorOff.into());
        }
        self.may_fly_other_plan()?;
        let mut fms = self.fms.clone();
        fms.fly_at_navigator(plan, self.flight.variation_deg, db, beside)?;
        self.go_on_along(fms, beside);
        Ok(())
    }

    /// Takes the plans as the pilot has now made them. The director must not follow another
    /// navigator than it was told to.
    pub(in crate::suite) fn go_on_along(&mut self, fms: Fms, beside: &mut dyn Beside) {
        let switched = fms.source != self.fms.source && self.nav.source == NavSource::Gps;
        let on_approach = self.is_on_approach();
        self.fms = fms;
        self.check_descent();
        self.show_missed(on_approach, beside);
        if switched {
            self.navigate(beside);
            let mut afcs = self.afcs.clone();
            afcs.source_chosen(true, &self.situation());
            self.afcs = afcs;
        }
    }

    /// An approach is flown, and not its missed approach.
    pub(in crate::suite) fn is_on_approach(&self) -> bool {
        self.fms.approach_active() && !self.fms.on_missed()
    }

    /// Where the missed approach has begun behind an approach that was flown, it is flown by
    /// satellite, whatever led down there (navigator's guide, "Automatic CDI Source Selection &
    /// Missed Approaches").
    pub(in crate::suite) fn show_missed(&mut self, on_approach: bool, beside: &mut dyn Beside) {
        if on_approach && self.fms.on_missed() {
            self.show(NavSource::Gps, None, beside);
        }
    }
}
