//! What becomes of the crew's commands: which of the two navigators does each, and how.

use crate::navdata::NavDb;
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::beside::Beside;
use crate::suite::fms::{
    ActiveLeg, FlightPlan, Fms, LegKind, Navigation, PlanChange, PlanRequest, PlanSource,
};

use super::{Here, NavigatorCommand, PlanCommand, PlanEdit};

impl Navigation {
    /// Does `change` to the plan it flies, or tells why it cannot be done and leaves it as it
    /// was.
    pub(in crate::suite::fms) fn work(
        &mut self,
        change: PlanChange,
        here: Here,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        match change {
            PlanChange::Edit(PlanEdit::Invert) => return self.turn_round(here, db),
            PlanChange::Edit(PlanEdit::Hold(..) | PlanEdit::AlongTrack(..))
                if !self.flies_procedures =>
            {
                return Err(PlanRefusal::NavigatorOnly.into());
            }
            PlanChange::Edit(PlanEdit::AlongTrack(index, nm)) => {
                return self.add_along((index, nm), here, db);
            }
            PlanChange::Edit(edit) => return self.change(here, db, |plan| plan.edit(edit, db)),
            PlanChange::Clear => *self = self.emptied(),
            PlanChange::Replace(plan) => {
                return self.change(here, db, |old| {
                    *old = *plan;
                    old.checked()
                });
            }
            PlanChange::ActivateLeg(index) => {
                let legs = &self.plan.legs;
                legs.get(index).ok_or(Refusal::NoSuchWaypoint)?;
                self.fly_leg(index, here.at);
            }
            PlanChange::DirectTo(point, course) => return self.direct_to(*point, course, here),
            PlanChange::DirectToHold(point, course, how) => {
                return self.direct_to_hold(*point, course, how, here, db);
            }
            PlanChange::Parallel(track) => return self.fly_beside(track),
            PlanChange::CancelDirect => self.cancel_direct(here),
            PlanChange::Load {
                airport,
                key,
                transition,
                activate,
            } => return self.load((airport, key, transition), activate, here, db),
            PlanChange::ActivateApproach => return self.activate_approach(here),
            PlanChange::SkipHold => return self.skip_hold(here),
            PlanChange::VectorsToFinal => return self.vectors_to_final(here),
            PlanChange::MissedApproach => return self.fly_missed(here),
            PlanChange::Obs(Some(course)) => return self.hold_course(course),
            PlanChange::Obs(None) => self.release_course(here),
            PlanChange::Suspend => return self.suspend(),
            PlanChange::Resume => return self.fly_on(here),
        }
        Ok(())
    }
}

impl Fms {
    /// A waypoint entered into a plan is among the recent ones.
    pub(in crate::suite::fms) fn remember_entered(&mut self, edit: &PlanEdit) {
        if let PlanEdit::Insert(_, point) = edit {
            self.remember(point);
        }
    }

    /// Does `command` to the plan that steers, or tells why it cannot be done. The caller
    /// keeps the plan that was when it cannot.
    pub(in crate::suite) fn command(
        &mut self,
        command: PlanCommand,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        self.command_unit(self.steering.source(), command, here, db, beside)
    }

    /// Does what the crew does at the external navigator's own controls.
    pub(in crate::suite) fn command_navigator(
        &mut self,
        command: NavigatorCommand,
        variation_deg: f64,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if !self.navigator.is_on() {
            return Err(PlanRefusal::NavigatorOff.into());
        }
        let here = self.navigator.here(variation_deg);
        let request = match command {
            NavigatorCommand::Plan(command) => {
                return self.command_unit(PlanSource::Navigator, command, here, db, beside);
            }
            NavigatorCommand::ReadMessages => PlanRequest::ReadMessages,
            NavigatorCommand::Scale(widest) => PlanRequest::Scale(widest),
            NavigatorCommand::RemainSuspended => PlanRequest::RemainSuspended,
        };
        self.navigator.ask(request, here, beside)
    }

    /// Has the external navigator fly `plan` instead of its own.
    pub(in crate::suite) fn fly_at_navigator(
        &mut self,
        plan: FlightPlan,
        variation_deg: f64,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if !self.navigator.is_on() {
            return Err(PlanRefusal::NavigatorOff.into());
        }
        let here = self.navigator.here(variation_deg);
        self.activate(PlanSource::Navigator, plan, here, db, beside)
    }

    fn command_unit(
        &mut self,
        unit: PlanSource,
        command: PlanCommand,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if !command.is_sound() {
            return Err(Refusal::ValueOutOfRange);
        }
        let was = self.unit(unit).clone();
        self.work(unit, command, here, db, beside)?;
        self.remember_direct(unit, was.leg.as_ref());
        // Only what the pilot does to the plan the display flies by itself is shared.
        if unit == PlanSource::Internal && self.steering.source() == unit {
            self.changed_from(&was, here, beside);
        }
        Ok(())
    }

    /// Holds a magnetic course through the active point, where one is held already.
    pub(in crate::suite) fn turn_held_course(
        &mut self,
        turned: impl FnOnce(f64) -> f64,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        let held = self.obs_deg().ok_or(Refusal::NoReference)?;
        let unit = self.steering.source();
        self.change_unit(unit, PlanChange::Obs(Some(turned(held))), here, db, beside)?;
        if unit == PlanSource::Internal {
            self.leg_changed();
        }
        Ok(())
    }

    /// Flies the missed approach of the approach in the plan that steers.
    pub(in crate::suite) fn fly_missed(
        &mut self,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        let unit = self.steering.source();
        self.change_unit(unit, PlanChange::MissedApproach, here, db, beside)
    }

    /// Has one of the two navigators do `change`.
    fn change_unit(
        &mut self,
        unit: PlanSource,
        change: PlanChange,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        match unit {
            PlanSource::Navigator => {
                let request = PlanRequest::Change(&change, db);
                self.navigator.ask(request, here, beside)
            }
            PlanSource::Internal => self.own.work(change, here, db),
        }
    }

    /// A point newly flown to by itself is among the recent ones.
    pub(in crate::suite::fms) fn remember_direct(
        &mut self,
        unit: PlanSource,
        before: Option<&ActiveLeg>,
    ) {
        let leg = self.unit(unit).leg.as_ref();
        let direct =
            leg.filter(|leg| Some(*leg) != before && !matches!(leg.kind, LegKind::Plan(_)));
        if let Some(point) = direct.and_then(|leg| leg.to.point().cloned()) {
            self.remember(&point);
        }
    }

    fn work(
        &mut self,
        unit: PlanSource,
        command: PlanCommand,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if let PlanCommand::Edit(edit) = &command {
            self.remember_entered(edit);
        }
        let change = match command {
            PlanCommand::Edit(edit) => PlanChange::Edit(edit),
            PlanCommand::Clear => PlanChange::Clear,
            PlanCommand::Replace(plan) => PlanChange::Replace(plan),
            PlanCommand::ActivateLeg(index) => PlanChange::ActivateLeg(index),
            PlanCommand::DirectTo(point, course) => PlanChange::DirectTo(point, course),
            PlanCommand::DirectToHold(point, course, how) => {
                PlanChange::DirectToHold(point, course, how)
            }
            PlanCommand::Parallel(track) => PlanChange::Parallel(track),
            PlanCommand::CancelDirect => PlanChange::CancelDirect,
            PlanCommand::Load {
                airport,
                key,
                transition,
                activate,
            } => PlanChange::Load {
                airport,
                key,
                transition,
                activate,
            },
            PlanCommand::ActivateApproach => PlanChange::ActivateApproach,
            PlanCommand::SkipHold => PlanChange::SkipHold,
            PlanCommand::VectorsToFinal => PlanChange::VectorsToFinal,
            PlanCommand::MissedApproach => PlanChange::MissedApproach,
            PlanCommand::Obs(course) => PlanChange::Obs(course),
            PlanCommand::Suspend => PlanChange::Suspend,
            PlanCommand::Resume => PlanChange::Resume,
            PlanCommand::Stored(stored) => {
                return self.stored_command(unit, stored, here, db, beside);
            }
            PlanCommand::User(user) => return self.user_command(user, here, beside),
            PlanCommand::Card(card) => return self.card_command(card, db),
            PlanCommand::Source(source) => return self.choose(source, here, beside),
            PlanCommand::Scale(scale) => {
                if unit == PlanSource::Navigator {
                    return Err(PlanRefusal::NavigatorScale.into());
                }
                self.scale = scale;
                return Ok(());
            }
            PlanCommand::SetTransition(transition) => {
                self.transition = transition;
                return Ok(());
            }
            PlanCommand::Crossfill(on) => {
                self.crossfill = on;
                if self.steering.source() == PlanSource::Internal {
                    self.catch_up(here, beside);
                }
                return Ok(());
            }
            PlanCommand::Send => return self.send(here, beside),
            PlanCommand::Receive(plan) => return self.receive(plan, here, beside),
            PlanCommand::Answer(answer) => return self.answer(unit, answer, here, db, beside),
        };
        self.change_unit(unit, change, here, db, beside)
    }
}
