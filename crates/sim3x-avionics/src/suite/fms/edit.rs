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
                let index = self.behind_hold(index);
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
                if leg.is_crew_hold() {
                    return Err(Refusal::NoSuchWaypoint);
                }
                self.move_waypoint(from, to)?;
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
            PlanEdit::Hold(index, how) => self.hold_at(index, how, db)?,
            // That of a plan in memory has no waypoints of the navigator.
            PlanEdit::AlongTrack(..) => return Err(PlanRefusal::NavigatorOnly.into()),
        }
        self.drop_loose_holds();
        self.checked()
    }

    /// Refuses a point between two of the approach.
    pub(super) fn keep_approach_whole(&self, index: usize) -> Result<(), Refusal> {
        let ours = |at: usize| {
            let origin = self.legs.get(at).map(|leg| &leg.origin);
            origin == Some(&PointOrigin::Procedure(ProcedureKind::Approach))
        };
        if ours(index) && index.checked_sub(1).is_some_and(ours) {
            return Err(PlanRefusal::PartOfApproach.into());
        }
        Ok(())
    }

    /// How many legs at the beginning and at the end are those of `old` still.
    fn unchanged(&self, old: &[PlanLeg]) -> (usize, usize) {
        let is_same = |(a, b): &(&PlanLeg, &PlanLeg)| a.is_same(b);
        let pairs = old.iter().zip(&self.legs);
        let first = pairs.take_while(is_same).count();
        let pairs = old.iter().skip(first).rev();
        let pairs = pairs.zip(self.legs.iter().skip(first).rev());
        (first, pairs.take_while(is_same).count())
    }

    /// Where the leg at `was` of `old`, the legs before a change, stands now. A point can stand
    /// in a plan more than once, so what has not changed around it counts first.
    pub(super) fn place_now(&self, old: &[PlanLeg], was: usize) -> Option<usize> {
        let leg = old.get(was)?;
        let (first, last) = self.unchanged(old);
        if was < first {
            return Some(was);
        }
        let from_end = old.len() - was;
        if from_end <= last {
            return self.legs.len().checked_sub(from_end);
        }
        let changed = first..self.legs.len() - last;
        let legs = self.legs.iter().enumerate();
        legs.filter(|(place, now)| changed.contains(place) && now.is_same(leg))
            .map(|(place, _)| place)
            .min_by_key(|place| place.abs_diff(was))
    }

    /// The place of the first leg behind those that were flown already, when the leg at `was` of
    /// `old` was flown and is gone, or all of them were and `was` is behind the last. None where nothing follows.
    pub(super) fn place_after(&self, old: &[PlanLeg], was: usize) -> Option<usize> {
        let (first, last) = self.unchanged(old);
        if was + last > old.len() {
            // What is left at the end was flown as well.
            return None;
        }
        let flown = old.get(first..was).unwrap_or_default();
        let is_flown = |leg: &&PlanLeg| flown.iter().any(|old| old.is_same(leg));
        let changed = self.legs.get(first..self.legs.len() - last);
        let still_there = changed.unwrap_or_default().iter().take_while(is_flown);
        let next = first + still_there.count();
        // A plan that begins anew begins at its first point, and the leg behind that is flown.
        let begins = |leg: &PlanLeg| !matches!(leg.origin, PointOrigin::Procedure(_));
        let is_start = next == 0 && was > 0 && self.legs.first().is_some_and(begins);
        Some(next + usize::from(is_start)).filter(|next| *next < self.legs.len())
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
        let behind = self.behind_hold(index + 1);
        self.keep_approach_whole(behind)?;
        self.insert(behind, legs);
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
        let old = self.plan.legs.clone();
        change(&mut self.plan)?;
        self.settle(&old, was_flying, here, db);
        Ok(())
    }

    /// Turns the active plan round. The point that is flown to stays the goal, and from there
    /// the flight goes back. Basis: assumed.
    pub(super) fn turn_round(&mut self, here: Here, db: &dyn NavDb) -> Result<(), Refusal> {
        // In the new order what lay ahead lies behind, also where a point stands in it twice.
        let was_flying = self.active_index();
        let mut old = self.plan.legs.clone();
        let was_flying = was_flying.and_then(|was| old.len().checked_sub(was + 1));
        old.reverse();
        self.plan.edit(PlanEdit::Invert, db)?;
        self.settle(&old, was_flying, here, db);
        Ok(())
    }

    /// After an edit: finds the active leg again, and the final path of the approach.
    pub(super) fn settle(
        &mut self,
        old: &[PlanLeg],
        was_flying: Option<usize>,
        here: Here,
        db: &dyn NavDb,
    ) {
        let goes_missed = self.goes_missed;
        self.rejoin(old, was_flying, here);
        self.goes_missed = goes_missed && self.has_missed_ahead();
        self.final_path = self.final_path_from(db);
    }

    /// Finds the active leg, which was at `was_flying` among the legs `old`, in a plan that has
    /// changed. If it is gone, the plan goes on with the first leg behind those that were flown
    /// already, or nothing is flown until there is one. Starts a plan that can be flown and was
    /// not being flown.
    pub(super) fn rejoin(&mut self, old: &[PlanLeg], was_flying: Option<usize>, here: Here) {
        let ended = self.has_ended.then_some(old.len());
        if let Some(index) = was_flying.and_then(|was| self.plan.place_now(old, was)) {
            self.follow_edit(index);
        } else if let Some(was) = was_flying.or(ended) {
            match self.plan.place_after(old, was) {
                Some(next) => self.fly_leg(next, here.at),
                None => self.end(),
            }
        } else if self.leg.is_none() && self.plan.legs.len() > 1 {
            self.fly_leg(1, here.at);
        }
    }

    /// The active leg is the plan's leg `index` after an edit. Its line stays, whatever stands
    /// before it now.
    pub(super) fn follow_edit(&mut self, index: usize) {
        let Some(leg) = &self.leg else {
            return;
        };
        let kind = match leg.kind {
            LegKind::Plan(_) => LegKind::Plan(index),
            LegKind::DirectToPlan(_) => LegKind::DirectToPlan(index),
            LegKind::Vectors(_) => LegKind::Vectors(index),
            LegKind::DirectTo => return,
        };
        let leg = ActiveLeg {
            kind,
            ..leg.clone()
        };
        self.leg = Some(leg.clone());
        if self.parallel.is_some() && !self.is_beside(index) {
            // From here on there is no course beside the plan.
            self.fly_leg(index, None);
            return;
        }
        let to = match kind {
            LegKind::Plan(_) => self.leg_at(index),
            _ => self.plan.legs.get(index).and_then(PlanLeg::straight),
        };
        let leg = to.map(|to| ActiveLeg { to, ..leg });
        if let Some(leg) = leg {
            self.go_on_along(leg);
        }
    }
}
