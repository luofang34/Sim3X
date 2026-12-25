//! Changes to a plan, and how the leg being flown follows them.

use alloc::borrow::ToOwned;
use alloc::vec;
use alloc::vec::Vec;

use crate::navdata::{FixRole, NavDb, ProcedureKind};
use crate::refusal::{PlanRefusal, Refusal};

use super::command::{Here, PlanEdit};
use super::{ActiveLeg, FlightPlan, LegKind, Navigation, PlanLeg, PointOrigin};

/// Legs a plan holds.
pub(super) const MAX_POINTS: usize = 300;

impl FlightPlan {
    /// Itself, unless it is longer than a plan can be.
    pub(super) fn checked(&self) -> Result<(), Refusal> {
        if self.is_too_long() {
            return Err(PlanRefusal::PlanFull.into());
        }
        Ok(())
    }

    /// It has more legs than a plan can have.
    #[must_use]
    pub fn is_too_long(&self) -> bool {
        self.legs.len() > MAX_POINTS
    }

    /// Leaves the legs a plan has room for. A procedure that would lose some of its own is
    /// taken out whole.
    pub(super) fn cut_to_length(&mut self) {
        let beyond = self.legs.iter().skip(MAX_POINTS);
        let cut: Vec<_> = beyond
            .filter_map(|leg| match leg.origin {
                PointOrigin::Procedure(kind) => Some(kind),
                _ => None,
            })
            .collect();
        for kind in cut {
            self.remove_procedure(kind);
        }
        self.legs.truncate(MAX_POINTS);
    }

    /// Makes a change to the plan.
    ///
    /// # Errors
    ///
    /// Why it cannot be made. The plan may be changed in part by then: keep a copy.
    pub fn edit(&mut self, edit: PlanEdit, db: &dyn NavDb) -> Result<(), Refusal> {
        match edit {
            PlanEdit::Insert(index, point) => {
                self.keep_approach_whole(index)?;
                self.insert(index, vec![PlanLeg::to(*point)]);
            }
            PlanEdit::InsertAirway { index, route, exit } => {
                self.insert_airway(index, &route, &exit, db)?;
            }
            PlanEdit::Remove(index) => {
                self.legs.get(index).ok_or(Refusal::NoSuchWaypoint)?;
                if self.is_fixed(index) {
                    return Err(PlanRefusal::PartOfApproach.into());
                }
                self.legs.remove(index);
            }
            PlanEdit::Move(from, to) => {
                let leg = self.legs.get(from).ok_or(Refusal::NoSuchWaypoint)?;
                if leg.origin == PointOrigin::Procedure(ProcedureKind::Approach) {
                    return Err(PlanRefusal::PartOfApproach.into());
                }
                let leg = self.legs.remove(from);
                let to = to.min(self.legs.len());
                self.keep_approach_whole(to)?;
                self.legs.insert(to, leg);
            }
            PlanEdit::Limit(index, limit) => {
                let leg = self.legs.get_mut(index);
                leg.ok_or(Refusal::NoSuchWaypoint)?.set_limit(limit);
            }
            PlanEdit::RemoveProcedure(kind) => self.remove_procedure(kind),
            PlanEdit::Invert if self.procedure(ProcedureKind::Approach).is_some() => {
                return Err(PlanRefusal::HasApproach.into());
            }
            PlanEdit::Invert => *self = self.inverted(),
            PlanEdit::Name(name) => self.name = name.filter(|name| !name.trim().is_empty()),
            PlanEdit::Fuel(gph) => self.fuel_gph = gph,
            PlanEdit::Speed(kt) => self.speed_kt = kt,
        }
        self.checked()
    }

    /// Refuses a point between two of the approach.
    fn keep_approach_whole(&self, index: usize) -> Result<(), Refusal> {
        let ours = |at: usize| {
            let origin = self.legs.get(at).map(|leg| &leg.origin);
            origin == Some(&PointOrigin::Procedure(ProcedureKind::Approach))
        };
        if ours(index) && index.checked_sub(1).is_some_and(ours) {
            return Err(PlanRefusal::PartOfApproach.into());
        }
        Ok(())
    }

    /// The leg at `index` is of the final segment of an approach, whose legs cannot be taken
    /// out one by one.
    #[must_use]
    pub fn is_fixed(&self, index: usize) -> bool {
        self.final_segment().contains(&index)
    }

    /// The legs from the one to the final approach fix to the one to the missed approach
    /// point.
    pub(super) fn final_segment(&self) -> core::ops::Range<usize> {
        let place = |role| self.legs.iter().position(|leg| leg.role() == role);
        match (place(FixRole::Final), place(FixRole::MissedApproachPoint)) {
            (Some(first), Some(last)) => first..last + 1,
            (Some(only), None) | (None, Some(only)) => only..only + 1,
            (None, None) => 0..0,
        }
    }

    fn insert_airway(
        &mut self,
        index: usize,
        route: &str,
        exit: &str,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let entry = self.legs.get(index).ok_or(Refusal::NoSuchWaypoint)?;
        let along = db.airway(route, entry.ident(), exit);
        if along.is_empty() {
            return Err(Refusal::AirwayNotJoined);
        }
        let legs = along
            .into_iter()
            .skip(1)
            .map(|point| PlanLeg::to(point).put_by(PointOrigin::Airway(route.to_owned())))
            .collect();
        self.keep_approach_whole(index + 1)?;
        self.insert(index + 1, legs);
        Ok(())
    }
}

impl Navigation {
    /// Does `change` to the active plan and goes on flying it.
    pub(super) fn change(
        &mut self,
        here: Here,
        db: &dyn NavDb,
        change: impl FnOnce(&mut FlightPlan) -> Result<(), Refusal>,
    ) -> Result<(), Refusal> {
        let was_flying = self.active_index();
        let flown = was_flying.and_then(|index| self.plan.legs.get(index).cloned());
        change(&mut self.plan)?;
        self.settle(flown.as_ref(), was_flying, here, db);
        Ok(())
    }

    /// After an edit: finds the active leg again, and the final path of the approach.
    pub(super) fn settle(
        &mut self,
        flown: Option<&PlanLeg>,
        was_flying: Option<usize>,
        here: Here,
        db: &dyn NavDb,
    ) {
        self.rejoin(flown, was_flying, here);
        self.final_path = self.final_path_from(db);
    }

    /// Finds the active leg in a plan that has changed, and starts a plan that can be
    /// flown and was not being flown.
    pub(super) fn rejoin(
        &mut self,
        flown: Option<&PlanLeg>,
        was_flying: Option<usize>,
        here: Here,
    ) {
        let found = flown.and_then(|flown| {
            self.plan
                .legs
                .iter()
                .enumerate()
                .filter(|(_, leg)| leg.is_same(flown))
                .map(|(index, _)| index)
                .min_by_key(|index| index.abs_diff(was_flying.unwrap_or(0)))
        });
        match (found, was_flying) {
            (Some(index), _) => self.follow_edit(index),
            // The leg that was flown is gone: the plan goes on with what took its place.
            (None, Some(next)) if next < self.plan.legs.len() => self.fly_leg(next, here.at),
            (None, Some(_)) => self.stop(),
            (None, None) => {}
        }
        if self.leg.is_none() && self.plan.legs.len() > 1 {
            self.fly_leg(1, here.at);
        }
    }

    /// The active leg is the plan's leg `index` after an edit. Its line stays, whatever stands
    /// before it now.
    fn follow_edit(&mut self, index: usize) {
        let Some(leg) = &self.leg else {
            return;
        };
        let kind = match leg.kind {
            LegKind::Plan(_) => LegKind::Plan(index),
            LegKind::DirectToPlan(_) => LegKind::DirectToPlan(index),
            LegKind::Vectors(_) => LegKind::Vectors(index),
            LegKind::DirectTo => return,
        };
        let to = match kind {
            LegKind::Plan(_) => self.leg_at(index),
            _ => self.plan.legs.get(index).and_then(PlanLeg::straight),
        };
        let leg = to.map(|to| ActiveLeg {
            kind,
            to,
            ..leg.clone()
        });
        if let Some(leg) = leg {
            self.go_on_along(leg);
        }
    }
}
