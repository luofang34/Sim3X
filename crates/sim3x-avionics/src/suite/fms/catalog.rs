//! The plans in the external navigator's own memory (190-01004-03 Rev. P, sec. 4.3.7). They are
//! others than those the display keeps: each of the two units has a list of its own.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::navdata::{Ident, NavDb, NavPoint, PointKind};
use crate::refusal::{PlanRefusal, Refusal};

use super::command::PlanEdit;
use super::procedure::Chosen;
use super::user::what_became_of;
use super::{FlightPlan, Navigation, PointOrigin};

/// Plans it holds.
pub const MAX_CATALOG: usize = 99;
/// The highest number that a plan has in a file which a unit has written. Nobody stores so many.
const HIGHEST: u32 = u32::MAX / 2;
/// Waypoints that a plan in it can have.
const MAX_WAYPOINTS: usize = 100;

/// A plan in the catalogue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogPlan {
    number: u32,
    /// What tells it from the others between the same ends. That of the first is not written.
    numeral: u8,
    plan: FlightPlan,
}

/// The plans of the external navigator, in the order of their names.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Catalog {
    plans: Vec<CatalogPlan>,
    /// The number of the one that came in last.
    last: u32,
    /// Waypoints of the crew as they were when this was written down. Empty while the unit is on.
    crew: Vec<NavPoint>,
}

impl CatalogPlan {
    /// Its number. It is the same while the plan is there, and no other has it.
    #[must_use]
    pub const fn number(&self) -> u32 {
        self.number
    }

    /// The plan.
    #[must_use]
    pub const fn plan(&self) -> &FlightPlan {
        &self.plan
    }

    /// Its name: where it begins and where it ends, with a numeral behind that if another plan
    /// had this name already (fig. 4-45).
    #[must_use]
    pub fn name(&self) -> String {
        let ends = self.plan.ends().into_iter().flatten();
        let ends: Vec<&str> = ends.map(|end| end.ident.as_str()).collect();
        let name = ends.join(" / ");
        match self.numeral {
            0 | 1 => name,
            numeral => format!("{name} {numeral}"),
        }
    }

    fn ends(&self) -> [Ident; 2] {
        let ident = |end: Option<&NavPoint>| end.map_or_else(Ident::default, |end| end.ident);
        self.plan.ends().map(ident)
    }

    fn is_called(&self, ends: [Ident; 2], numeral: u8) -> bool {
        self.numeral == numeral && self.ends() == ends
    }
}

impl FlightPlan {
    /// It as the navigator stores it. What is set at the display it does not know, and the
    /// altitudes of the crew are for one flight (sec. 4.3.3.2), as is the time at which it
    /// expects to go on from a hold.
    fn to_store(&self) -> Self {
        let mut legs = self.legs.clone();
        let is_loose = |leg: &&mut super::PlanLeg| !matches!(leg.origin, PointOrigin::Procedure(_));
        for leg in legs.iter_mut().filter(is_loose) {
            leg.forget_flight();
        }
        Self {
            legs,
            procedures: self.procedures.clone(),
            ..Self::default()
        }
    }
}

impl Catalog {
    /// All of them.
    #[must_use]
    pub fn plans(&self) -> &[CatalogPlan] {
        &self.plans
    }

    /// The place of the one that came in last, while it is there.
    #[must_use]
    pub fn newest(&self) -> Option<usize> {
        self.place(self.last).ok()
    }

    /// Whether `plan` can be stored now. The one that is there already cannot be stored again,
    /// only copied.
    ///
    /// # Errors
    ///
    /// Why it cannot.
    pub fn takes(&self, plan: &FlightPlan) -> Result<(), Refusal> {
        if plan.legs.is_empty() {
            return Err(Refusal::NoSuchPlan);
        }
        if plan.points().count() > MAX_WAYPOINTS {
            return Err(PlanRefusal::PlanFull.into());
        }
        // Who shows whether it can be stored asks with every step, so it is only copied to be
        // compared where one could be the same.
        let like_it = |kept: &&CatalogPlan| {
            kept.plan.legs.len() == plan.legs.len() && kept.plan.ends() == plan.ends()
        };
        let mut like_it = self.plans.iter().filter(like_it).peekable();
        if like_it.peek().is_some() {
            let plan = plan.to_store();
            if like_it.any(|kept| kept.plan == plan) {
                return Err(PlanRefusal::PlanExists.into());
            }
        }
        self.has_room()
    }

    fn has_room(&self) -> Result<(), Refusal> {
        let is_free = self.plans.len() < MAX_CATALOG;
        is_free.then_some(()).ok_or(Refusal::MemoryFull)
    }

    /// Stores `plan` (sec. 4.3.1).
    ///
    /// # Errors
    ///
    /// Why it does not [take](Self::takes) it.
    pub fn store(&mut self, plan: &FlightPlan) -> Result<(), Refusal> {
        self.takes(plan)?;
        self.put_in(plan.to_store());
        Ok(())
    }

    /// Copies the plan with this `number` (sec. 4.3.7.5).
    ///
    /// # Errors
    ///
    /// There is none, or no room for another.
    pub fn copy(&mut self, number: u32) -> Result<(), Refusal> {
        let plan = self.plan(number)?.clone();
        self.has_room()?;
        self.put_in(plan);
        Ok(())
    }

    /// The number that the next new plan has.
    #[must_use]
    pub const fn next(&self) -> u32 {
        self.last.wrapping_add(1)
    }

    /// Does `edit` to the plan with this `number` (sec. 4.3.7.4). Where there is none, one with
    /// this number comes into being, and one without a leg is none.
    ///
    /// # Errors
    ///
    /// Why it cannot be done. The plan is as it was then.
    pub fn change(&mut self, number: u32, edit: PlanEdit, db: &dyn NavDb) -> Result<(), Refusal> {
        self.rewrite(number, |plan| match edit {
            PlanEdit::AlongTrack(index, nm) => plan.add_along(index, nm).map(drop),
            edit => plan.edit(edit, db),
        })
    }

    /// Loads the procedure `chosen` into that plan, the way the navigator does it that has
    /// `flown`.
    ///
    /// # Errors
    ///
    /// Why it cannot be done. The plan is as it was then.
    pub fn load(
        &mut self,
        number: u32,
        chosen: Chosen,
        flown: &Navigation,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let how = flown.loading();
        self.rewrite(number, |plan| plan.load_chosen(chosen, how, db).map(drop))
    }

    fn rewrite(
        &mut self,
        number: u32,
        change: impl FnOnce(&mut FlightPlan) -> Result<(), Refusal>,
    ) -> Result<(), Refusal> {
        let mut plan = self.plan(number).cloned().unwrap_or_default();
        change(&mut plan)?;
        plan.checked()?;
        if plan.points().count() > MAX_WAYPOINTS {
            return Err(PlanRefusal::PlanFull.into());
        }
        let plan = plan.to_store();
        let place = self.place(number).ok();
        match (place, plan.legs.is_empty()) {
            (Some(place), true) => {
                self.plans.remove(place);
            }
            (Some(place), false) => self.change_at(place, |kept| *kept = plan),
            (None, true) => {}
            (None, false) => {
                self.has_room()?;
                self.put_in_as(number, plan);
            }
        }
        self.sort();
        Ok(())
    }

    /// Takes the plan with this `number` out (sec. 4.3.7.6).
    ///
    /// # Errors
    ///
    /// There is none.
    pub fn delete(&mut self, number: u32) -> Result<(), Refusal> {
        let place = self.place(number)?;
        self.plans.remove(place);
        Ok(())
    }

    /// Takes all of them out (sec. 4.3.8.2).
    pub fn clear(&mut self) {
        self.plans.clear();
    }

    /// The plan with this `number` for a flight, the other way round if `is_inverted`
    /// (sec. 4.3.7.1 and 4.3.7.2).
    ///
    /// # Errors
    ///
    /// There is none, or it cannot be turned round.
    pub fn to_fly(
        &self,
        number: u32,
        is_inverted: bool,
        db: &dyn NavDb,
    ) -> Result<FlightPlan, Refusal> {
        let mut plan = self.plan(number)?.clone();
        if is_inverted {
            plan.edit(PlanEdit::Invert, db)?;
        }
        Ok(plan)
    }

    /// Takes the procedures of all plans as the present database has them, the way the navigator
    /// loads them that has `flown`. Tells whether one is no longer in it: it is no longer in the
    /// plans either.
    pub fn look_up_again(&mut self, flown: &Navigation, db: &dyn NavDb) -> bool {
        let mut lost = false;
        self.change_all(|plan| lost |= plan.look_up_stored(flown.loading(), db));
        lost
    }

    /// The waypoint `before` of the crew has become `point`.
    pub fn move_point(&mut self, before: &NavPoint, point: &NavPoint) {
        self.change_all(|plan| plan.move_point(before, point));
    }

    /// It as it is kept while the unit is off, with the waypoints of the `crew` that its plans have
    /// by name. Without them [`Self::follow`] could not tell a waypoint that was changed from
    /// another one with the name of a deleted one.
    #[must_use]
    pub fn beside(&self, crew: &[NavPoint]) -> Self {
        let points = self.plans.iter().flat_map(|kept| kept.plan.points());
        let own = points.filter(|point| point.kind == PointKind::User);
        let names: BTreeSet<Ident> = own.map(|point| point.ident).collect();
        let crew = crew.iter().filter(|point| names.contains(&point.ident));
        Self {
            crew: crew.cloned().collect(),
            ..self.clone()
        }
    }

    /// These are the waypoints of the `crew` now. The display can have changed one while nobody
    /// was there to tell these plans of it.
    pub fn follow(&mut self, crew: &[NavPoint]) {
        for before in core::mem::take(&mut self.crew) {
            let now = what_became_of(&before, crew);
            if let Some(now) = now.filter(|now| **now != before) {
                self.move_point(&before, now);
            }
        }
    }

    /// Without what no unit has written: the memory is a file that anything may have happened
    /// to.
    #[must_use]
    pub fn sound(mut self) -> Self {
        let read = core::mem::take(&mut self.plans).into_iter();
        self.crew.retain(|point| point.at.is_on_earth());
        self.last = Some(self.last).filter(|last| *last <= HIGHEST).unwrap_or(0);
        for kept in read.filter(|kept| kept.plan.is_sound()).take(MAX_CATALOG) {
            let is_alike = |other: &CatalogPlan| {
                other.number == kept.number || other.is_called(kept.ends(), kept.numeral)
            };
            if kept.number > HIGHEST || self.plans.iter().any(is_alike) {
                self.put_in(kept.plan);
            } else {
                self.last = self.last.max(kept.number);
                self.plans.push(kept);
            }
        }
        self.sort();
        self
    }

    fn place(&self, number: u32) -> Result<usize, Refusal> {
        let place = self.plans.iter().position(|kept| kept.number == number);
        place.ok_or(Refusal::NoSuchPlan)
    }

    /// The plan with this `number`.
    ///
    /// # Errors
    ///
    /// There is none.
    pub fn plan(&self, number: u32) -> Result<&FlightPlan, Refusal> {
        let kept = self.plans.get(self.place(number)?);
        kept.map(CatalogPlan::plan).ok_or(Refusal::NoSuchPlan)
    }

    fn put_in(&mut self, plan: FlightPlan) {
        self.put_in_as(self.next(), plan);
    }

    fn put_in_as(&mut self, number: u32, plan: FlightPlan) {
        self.last = self.last.max(number);
        self.plans.push(CatalogPlan {
            number,
            numeral: 0,
            plan,
        });
        self.name(self.plans.len().saturating_sub(1));
        self.sort();
    }

    /// Does `change` to every plan.
    fn change_all(&mut self, mut change: impl FnMut(&mut FlightPlan)) {
        for place in 0..self.plans.len() {
            self.change_at(place, &mut change);
        }
        self.sort();
    }

    /// Does `change` to the plan at `place`. With other ends then it has another name.
    fn change_at(&mut self, place: usize, change: impl FnOnce(&mut FlightPlan)) {
        let Some(kept) = self.plans.get_mut(place) else {
            return;
        };
        let ends = kept.ends();
        change(&mut kept.plan);
        if kept.ends() != ends {
            self.name(place);
        }
    }

    /// Gives the plan at `place` the first numeral that no other between its ends has.
    fn name(&mut self, place: usize) {
        let Some(ends) = self.plans.get(place).map(CatalogPlan::ends) else {
            return;
        };
        let is_free = |numeral: &u8| {
            let mut others = self.plans.iter().enumerate();
            !others.any(|(at, kept)| at != place && kept.is_called(ends, *numeral))
        };
        // There are more of them than plans.
        let numeral = (1..=u8::MAX).find(is_free).unwrap_or(1);
        if let Some(kept) = self.plans.get_mut(place) {
            kept.numeral = numeral;
        }
    }

    fn sort(&mut self) {
        self.plans.sort_by_cached_key(|kept| {
            let ends = kept.plan.ends().into_iter().flatten();
            let ends: Vec<Ident> = ends.map(|end| end.ident).collect();
            (ends, kept.numeral)
        });
    }
}
