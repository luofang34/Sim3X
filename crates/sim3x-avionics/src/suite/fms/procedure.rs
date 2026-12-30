//! Loading and flying departures, arrivals and approaches.
//!
//! They are the instrument navigator's. The display's own receiver flies none of them, or the
//! final course of an approach where it stands alone.

use alloc::string::String;

use crate::earth::{LatLon, wrap_360};
use crate::navdata::{ApproachGuidance, FixRole, NavDb, ProcedureKind, final_course};
use crate::refusal::{PlanRefusal, Refusal};

use super::approach::{FinalPath, runway_end};
use super::command::Here;
use super::plan::Loading;
use super::sequence::SequenceEvent;
use super::visual::{is_visual_key, visual_final_path, visual_legs};
use super::{
    ActiveLeg, FlightPlan, LegKind, LoadedProcedure, Navigation, PlanLeg, PlanSource, Sequence,
};

/// Distance before the final approach fix the final course is drawn and flown from.
const EXTENSION_NM: f64 = 30.0;

/// A procedure's airport, the database's name for it, and the transition.
pub(super) type Chosen = (String, String, Option<String>);

/// How the final course leads to the final approach fix.
struct WayToFinal {
    /// The place in the plan of the leg to that fix.
    index: usize,
    /// That leg, flown straight.
    to: PlanLeg,
    fix: LatLon,
    inbound_deg: f64,
}

impl FlightPlan {
    /// Loads a procedure where one of its kind belongs, `how` a unit does. Returns its kind.
    pub(super) fn load_chosen(
        &mut self,
        (airport, key, transition): Chosen,
        how: Loading,
        db: &dyn NavDb,
    ) -> Result<ProcedureKind, Refusal> {
        let (head, mut legs) = match db.procedure_head(&airport, &key) {
            Some(head) => (head, db.procedure(&airport, &key, transition.as_deref())),
            None => visual_legs(&airport, &key, db).ok_or(Refusal::NoSuchProcedure)?,
        };
        if how.final_only {
            legs = final_course(&legs).to_vec();
        }
        if legs.is_empty() {
            return Err(Refusal::ProcedureNotFlyable);
        }
        self.load(
            LoadedProcedure::of(&airport, &head, transition, db),
            legs,
            how,
        );
        self.checked()?;
        Ok(head.kind)
    }
}

impl Navigation {
    /// The way along the procedure that the databases call `key`, alone and as this unit would
    /// load it. Nobody flies it.
    ///
    /// # Errors
    ///
    /// Why it cannot be loaded.
    pub fn along_procedure(
        &self,
        (airport, key): (&str, &str),
        transition: Option<&str>,
        db: &dyn NavDb,
    ) -> Result<Self, Refusal> {
        let chosen = (airport.into(), key.into(), transition.map(String::from));
        let mut way = self.emptied();
        way.plan.load_chosen(chosen, self.loading(), db)?;
        Ok(way)
    }

    fn takes_procedures(&self) -> Result<(), Refusal> {
        let taken = (self.flies_procedures || self.final_course_only).then_some(());
        taken.ok_or(PlanRefusal::NavigatorOnly.into())
    }

    pub(super) fn load(
        &mut self,
        chosen: Chosen,
        activate: bool,
        here: Here,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        self.takes_procedures()?;
        let vectors = chosen.2.is_none() && !self.final_course_only;
        let mut kind = ProcedureKind::Approach;
        let how = Loading {
            keeps_missed: self.leave_missed(&chosen, here, db)?,
            ..self.loading()
        };
        self.change(here, db, |plan| {
            kind = plan.load_chosen(chosen, how, db)?;
            Ok(())
        })?;
        if kind != ProcedureKind::Approach {
            return Ok(());
        }
        if activate {
            return if vectors {
                self.vectors_to_final(here)
            } else {
                self.activate_approach(here)
            };
        }
        // Loading an approach ends a direct-to outside the plan and leads to the approach.
        let astray = self
            .leg
            .as_ref()
            .is_some_and(|leg| leg.kind == LegKind::DirectTo);
        if astray && here.at.is_some() {
            return self.activate_approach(here);
        }
        Ok(())
    }

    /// How this unit loads a procedure.
    pub(super) fn loading(&self) -> Loading {
        Loading {
            final_only: self.final_course_only,
            over_destination: self.source == PlanSource::Navigator,
            keeps_missed: false,
        }
    }

    /// Before the approach that is `chosen` only the missed approach stays that is flown
    /// (navigator's guide, "Selecting an Approach"). The rest of its approach goes in a step of
    /// its own: the new one can have the same missed approach, and the leg that is flown would
    /// be found again in that. Returns whether one stays.
    fn leave_missed(
        &mut self,
        (airport, key, _): &Chosen,
        here: Here,
        db: &dyn NavDb,
    ) -> Result<bool, Refusal> {
        let head = db.procedure_head(airport, key);
        let is_approach =
            head.is_some_and(|head| head.kind == ProcedureKind::Approach) || is_visual_key(key);
        let flown = self.active_index();
        let Some(flown) = flown.filter(|_| is_approach && self.on_missed()) else {
            return Ok(false);
        };
        self.change(here, db, |plan| {
            plan.leave_missed(flown);
            Ok(())
        })?;
        Ok(true)
    }

    /// The final path of the approach in the plan as it is published, whatever the pilot has
    /// made of its legs.
    pub(super) fn final_path_from(&self, db: &dyn NavDb) -> Option<FinalPath> {
        let approach = self.approach()?;
        let (ident, key) = (&approach.airport, &approach.key);
        let airport = db.airport(ident);
        let runway = airport.as_ref().zip(approach.runway.as_deref());
        let runway = runway.and_then(|(airport, runway)| runway_end(airport, runway));
        if approach.guidance == ApproachGuidance::Visual && is_visual_key(key) {
            return Some(visual_final_path(runway?, db));
        }
        let legs = db.procedure(ident, key, approach.transition.as_deref());
        let record = db.path_point(ident, key);
        FinalPath::of(approach.guidance, &legs, runway, record.as_ref())
    }

    fn first_with(&self, role: impl Fn(&PlanLeg) -> bool) -> Option<usize> {
        self.plan.legs.iter().position(role)
    }

    /// The approach in the plan can be flown from its first fix, and is not on the way from there
    /// already.
    #[must_use]
    pub fn offers_approach(&self) -> bool {
        let is_flown = self.approach_active() && !self.on_vectors() && !self.on_missed();
        self.first_of_approach().is_ok() && !is_flown
    }

    /// Its final course can be flown to from vectors, and is not already.
    #[must_use]
    pub fn offers_vectors(&self) -> bool {
        self.way_to_final().is_ok() && !self.on_vectors()
    }

    /// Its missed approach can be flown: from its point, or by going on from there without another
    /// word.
    #[must_use]
    pub fn offers_missed(&self) -> bool {
        self.takes_procedures().is_ok() && !self.goes_missed && self.has_missed_ahead()
    }

    /// The place of the first leg of the approach.
    fn first_of_approach(&self) -> Result<usize, Refusal> {
        self.takes_procedures()?;
        let begin = self.plan.begin_of(ProcedureKind::Approach);
        begin.ok_or(Refusal::NoApproach)
    }

    /// The final course to the final approach fix, from far out.
    fn way_to_final(&self) -> Result<WayToFinal, Refusal> {
        self.takes_procedures()?;
        let index = self
            .first_with(|leg| leg.role() == FixRole::Final)
            .ok_or(Refusal::NoApproach)?;
        let to = self.plan.legs.get(index).and_then(PlanLeg::straight);
        let to = to.ok_or(Refusal::NoApproach)?;
        let fix = to.place().ok_or(Refusal::NoApproach)?;
        let next = self.plan.legs.get(index + 1);
        let inbound_deg = next
            .and_then(|next| next.figures(Some(fix), true).course_deg)
            .or(self.final_path.map(|path| path.course_deg))
            .ok_or(Refusal::NoFinalCourse)?;
        Ok(WayToFinal {
            index,
            to,
            fix,
            inbound_deg,
        })
    }

    /// Direct to the first fix, which also ends vectors to the final course.
    pub(super) fn activate_approach(&mut self, here: Here) -> Result<(), Refusal> {
        let first = self.first_of_approach()?;
        let at = here.at.ok_or(Refusal::NoPosition)?;
        self.fly_direct_to_leg(first, at).ok_or(Refusal::NoApproach)
    }

    /// The final course is flown to the final approach fix from far out. While that fix lies
    /// behind, the plan waits (navigator's guide, "Points to Remember for All Procedures").
    pub(super) fn vectors_to_final(&mut self, here: Here) -> Result<(), Refusal> {
        let WayToFinal {
            index,
            to,
            fix,
            inbound_deg,
        } = self.way_to_final()?;
        let back = wrap_360(inbound_deg + 180.0);
        self.begin(ActiveLeg {
            kind: LegKind::Vectors(index),
            from: Some(fix.moved(back, EXTENSION_NM)),
            from_ident: String::new(),
            to,
        });
        let is_beyond = |at: LatLon| at.about(fix, inbound_deg).along_nm > 0.0;
        if here.at.is_some_and(is_beyond) {
            self.change_sequence(SequenceEvent::BegunBeyond);
        }
        Ok(())
    }

    /// Flies the missed approach of the approach that is flown: from its point at once, and
    /// before that along the approach to there first (navigator's guide, "Flying the Missed
    /// Approach").
    pub(super) fn fly_missed(&mut self, here: Here) -> Result<(), Refusal> {
        self.takes_procedures()?;
        if !self.offers_missed() {
            return Err(Refusal::NoMissedApproach);
        }
        let is_there = self.waits_at_end() && self.sequence == Sequence::Suspended;
        if let Some(next) = self.next_index().filter(|_| is_there) {
            self.fly_leg(next, here.at);
            return Ok(());
        }
        self.release_course(here);
        self.change_sequence(SequenceEvent::Resume);
        self.goes_missed = self.has_missed_ahead();
        Ok(())
    }
}
