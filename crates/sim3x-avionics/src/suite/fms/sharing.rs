//! What passes between the display's own plan and that of the external navigator.

use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::navdata::NavDb;
use crate::refusal::{PlanRefusal, Refusal};
use crate::sensed::NavigatorLink;
use crate::suite::beside::Beside;

use super::plan::is_at;
use super::steering::{Health, Steering};
use super::{
    ActiveLeg, Answer, FlightPlan, Fms, Here, LegKind, Navigation, PlanLeg, PlanRequest,
    PlanSource, PointOrigin,
};

/// How far the navigator is behind the display's own plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum Apart {
    /// It has what the pilot last made of it.
    #[default]
    InStep,
    /// It has not the plan as the pilot changed it.
    Plan,
    /// The pilot flies another leg, which is never sent.
    Leg,
}

impl FlightPlan {
    /// The plan as the display's own receiver can fly it: its procedures are a row of
    /// waypoints and its altitudes are gone. With it the place in that row of every leg: that
    /// of the point it ends at, or of the next one.
    fn converted(&self) -> (Self, Vec<usize>) {
        let mut row: Vec<PlanLeg> = Vec::with_capacity(self.legs.len());
        let mut places = Vec::with_capacity(self.legs.len());
        for leg in &self.legs {
            let Some(end) = leg.ends_at() else {
                places.push(row.len());
                continue;
            };
            let before = row.last().and_then(PlanLeg::point);
            if before.is_none_or(|before| !is_at(before, end)) {
                let origin = match &leg.origin {
                    PointOrigin::Procedure(_) => PointOrigin::Pilot,
                    origin => origin.clone(),
                };
                row.push(PlanLeg::to(end.clone()).put_by(origin));
            }
            places.push(row.len().saturating_sub(1));
        }
        let plan = Self {
            legs: row,
            procedures: Vec::new(),
            ..self.clone()
        };
        (plan, places)
    }
}

impl Navigation {
    /// The navigator's plan as the display's `own` receiver flies it on `here`: along the
    /// same leg if that is a line to a point, else to the next point.
    fn handed_to(&self, own: &Self, here: Here) -> Self {
        if own.flies_procedures {
            return Self {
                source: own.source,
                ..self.clone()
            };
        }
        let (plan, places) = self.plan.converted();
        let place = |index: usize| places.get(index).copied();
        let kind = self.leg.as_ref().and_then(|leg| match leg.kind {
            LegKind::DirectTo => Some(LegKind::DirectTo),
            LegKind::DirectToPlan(index) => place(index).map(LegKind::DirectToPlan),
            LegKind::Plan(index) | LegKind::Vectors(index) => place(index).map(LegKind::Plan),
        });
        let mut next = Self {
            plan,
            has_ended: self.has_ended,
            ..own.emptied()
        };
        let Some((leg, kind)) = self.leg.as_ref().zip(kind) else {
            return next;
        };
        match kind {
            LegKind::DirectTo => {
                let to = leg.to.point().cloned().map(PlanLeg::to);
                next.leg = to.map(|to| ActiveLeg { to, ..leg.clone() });
            }
            LegKind::Plan(index) | LegKind::DirectToPlan(index) | LegKind::Vectors(index) => {
                next.fly_leg(index, here.at);
                if let Some(own) = next
                    .leg
                    .as_mut()
                    .filter(|_| leg.from.is_some() && self.parallel.is_none())
                {
                    own.kind = kind;
                    own.from = leg.from;
                    own.from_ident.clone_from(&leg.from_ident);
                }
            }
        }
        // What was waited for on the way round a hold or on a heading is not in that plan.
        if self.ends_at_a_place() && !leg.to.is_hold() {
            next.sequence = self.sequence;
        }
        next
    }

    /// Goes on with the plan of `other`: along the same leg if that is in it,
    /// else along the leg `other` flies.
    pub(super) fn take(&mut self, other: &Self, here: Here) {
        let was_flying = self.active_index();
        let old = core::mem::replace(&mut self.plan, other.plan.clone()).legs;
        let stays = was_flying.is_some_and(|was| self.plan.place_now(&old, was).is_some());
        if stays {
            self.rejoin(&old, was_flying, here);
        } else if other.has_ended {
            self.end();
        } else {
            let next = other.active_index().unwrap_or(1);
            self.fly_leg(next.min(self.plan.legs.len().saturating_sub(1)), here.at);
        }
        self.final_path = other.final_path;
    }

    /// Makes `plan` the active one, with its procedures as the present database has them. An
    /// approach in it is loaded, not flown to.
    pub(super) fn fly_plan(&mut self, plan: FlightPlan, here: Here, db: &dyn NavDb) {
        let mut fresh = self.emptied();
        fresh.plan = plan;
        fresh.plan.look_up_again(fresh.loading(), db);
        fresh.settle(&[], None, here, db);
        *self = fresh;
    }

    /// There is nothing to fly.
    fn is_idle(&self) -> bool {
        self.leg.is_none() && self.plan.legs.is_empty()
    }
}

impl Fms {
    /// Lets the navigator steer that can, after the external one has been heard.
    pub(super) fn follow(&mut self, here: Here, beside: &mut dyn Beside) {
        if self.navigator.health == Health::Working {
            self.catch_up(here, beside);
        }
        let went_on = self.apart != Apart::InStep;
        self.steer(
            self.steering.follow(self.navigator.health, went_on),
            here,
            beside,
        );
    }

    /// Lets the navigator steer that the pilot chooses.
    pub(super) fn choose(
        &mut self,
        source: PlanSource,
        here: Here,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        let next = self
            .steering
            .choose(source, self.navigator.health, self.fitted)?;
        self.steer(next, here, beside);
        Ok(())
    }

    pub(super) fn steer(&mut self, next: Steering, here: Here, beside: &mut dyn Beside) {
        match (core::mem::replace(&mut self.steering, next), next) {
            (Steering::External, Steering::Internal | Steering::Reverted) => {
                if !self.navigator.flown.is_idle() {
                    self.own = self.navigator.flown.handed_to(&self.own, here);
                } else if next == Steering::Reverted {
                    // Nothing was flown, and nothing is begun without the pilot.
                    self.own.stop();
                } else {
                    self.own.resume(here.at);
                }
                self.apart = Apart::InStep;
            }
            (Steering::Internal | Steering::Reverted, Steering::External) => {
                self.apart = Apart::InStep;
                // What waits for an answer goes to the unit that will fly it.
                if let Some(plan) = &self.received {
                    let request = PlanRequest::Receive(plan);
                    if self.navigator.ask(request, here, beside).is_ok() {
                        self.received = None;
                    }
                }
            }
            _ => {}
        }
    }

    /// The navigator hears the display.
    #[must_use]
    pub fn reaches_navigator(&self) -> bool {
        self.navigator.link == NavigatorLink::Working
    }

    /// After the pilot has changed the display's own plan, or how it is flown, from what it
    /// `was`: only plans of more than one leg are shared, and never a leg by itself.
    pub(super) fn changed_from(&mut self, was: &Navigation, here: Here, beside: &mut dyn Beside) {
        if self.own.plan != was.plan {
            self.apart = Apart::Plan;
            self.catch_up(here, beside);
        } else if self.own.leg != was.leg || self.own.obs_deg() != was.obs_deg() {
            self.leg_changed();
        }
    }

    /// The pilot flies another leg of the display's own plan, or another course.
    pub(super) const fn leg_changed(&mut self) {
        self.apart = Apart::Leg;
    }

    /// The display has a plan that it shares and the navigator has not. It comes to a navigator
    /// that [takes it](super::NavigatorUnit::takes_plans).
    #[must_use]
    pub fn offers_plan(&self) -> bool {
        let shares = self.crossfill && self.own.plan.legs.len() > 1;
        self.apart == Apart::Plan && shares && self.reaches_navigator()
    }

    /// Sends the navigator the plan it has not, when both share them.
    pub(super) fn catch_up(&mut self, here: Here, beside: &mut dyn Beside) {
        if !self.offers_plan() || !self.navigator.takes_plans {
            return;
        }
        let request = PlanRequest::Take(&self.own);
        if self.navigator.ask(request, here, beside).is_ok() {
            self.apart = Apart::InStep;
        }
    }

    /// Sends the navigator the display's own plan because the pilot says so.
    pub(super) fn send(&mut self, here: Here, beside: &mut dyn Beside) -> Result<(), Refusal> {
        if self.own.plan.legs.is_empty() {
            return Err(Refusal::NoSuchPlan);
        }
        if !self.reaches_navigator() {
            return Err(PlanRefusal::NavigatorLost.into());
        }
        if !self.navigator.takes_plans {
            return Err(PlanRefusal::NavigatorDeclines.into());
        }
        let request = PlanRequest::Take(&self.own);
        self.navigator.ask(request, here, beside)?;
        if self.apart == Apart::Plan {
            self.apart = Apart::InStep;
        }
        Ok(())
    }

    /// A plan comes in from outside, for the unit that steers, with as many legs as there
    /// is room for.
    pub(super) fn receive(
        &mut self,
        mut plan: alloc::boxed::Box<FlightPlan>,
        here: Here,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        plan.cut_to_length();
        match self.steering.source() {
            PlanSource::Navigator => {
                let request = PlanRequest::Receive(&plan);
                self.navigator.ask(request, here, beside)?;
            }
            PlanSource::Internal => self.received = Some(plan),
        }
        Ok(())
    }

    /// The pilot's answer to a plan that has come in to `unit`. What the display can refuse it
    /// refuses before the navigator is asked.
    pub(super) fn answer(
        &mut self,
        unit: PlanSource,
        answer: Answer,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        let waiting = match unit {
            PlanSource::Navigator => &self.navigator.received,
            PlanSource::Internal => &self.received,
        };
        let plan = waiting.clone().ok_or(Refusal::NoSuchPlan)?;
        if answer == Answer::Store {
            self.keep((*plan).clone())?;
        }
        match (unit, answer) {
            (PlanSource::Navigator, Answer::Activate) => {
                return self
                    .navigator
                    .ask(PlanRequest::FlyReceived(db), here, beside);
            }
            (PlanSource::Navigator, Answer::Ignore | Answer::Store) => {
                return self.navigator.ask(PlanRequest::DropReceived, here, beside);
            }
            (PlanSource::Internal, Answer::Activate) => self.own.fly_plan(*plan, here, db),
            (PlanSource::Internal, Answer::Ignore | Answer::Store) => {}
        }
        self.received = None;
        Ok(())
    }

    /// Makes `plan` the active one of `unit`.
    pub(super) fn activate(
        &mut self,
        unit: PlanSource,
        plan: FlightPlan,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        match unit {
            PlanSource::Navigator => {
                let request = PlanRequest::Fly(&plan, db);
                self.navigator.ask(request, here, beside)?;
            }
            PlanSource::Internal => self.own.fly_plan(plan, here, db),
        }
        Ok(())
    }
}
