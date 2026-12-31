//! One navigator at work: its plan, the leg being flown and the guidance along it.

use alloc::string::{String, ToString};

use avionics_plan::ApproachService;
use serde::{Deserialize, Serialize};

use crate::aircraft::{Navigators, OwnProcedures};
use crate::earth::LatLon;
use crate::legs::{End, Flown, Path};
use crate::navdata::{ApproachGuidance, FixRole, NavPoint, ProcedureKind};

use super::lines::KeptLines;
use super::plan::is_at;
use super::{
    ActiveLeg, FinalPath, FlightPlan, GlidepathSignal, GpsGuidance, LegKind, LoadedProcedure,
    ParallelTrack, PlanLeg, PlanSource, PointOrigin, Sequence, sequence::SequenceEvent,
};

/// A flight plan and how far it has been flown. The external navigator has one and the
/// display has one.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Navigation {
    /// Which of the two this is.
    pub source: PlanSource,
    /// It flies departures, arrivals and approaches.
    pub flies_procedures: bool,
    /// It flies the final course of an approach and nothing else of the procedures.
    pub final_course_only: bool,
    /// The active flight plan.
    pub plan: FlightPlan,
    /// The leg being flown.
    pub leg: Option<ActiveLeg>,
    /// The line of that leg and the place of the aircraft on it, once there has been a
    /// position.
    pub(super) flown: Option<Flown>,
    /// The course beside the plan that is flown.
    pub(super) parallel: Option<ParallelTrack>,
    /// The hold at the end of a course direct to a point outside the plan.
    pub(super) holds_there: Option<PlanLeg>,
    /// The pilot leaves the hold that is flown: its line is to be drawn back to the fix.
    pub(super) leaves_hold: bool,
    /// The crew has chosen the missed approach before its point: it is flown on from there
    /// without another word.
    pub(super) goes_missed: bool,
    /// All legs of the plan were flown when the last one was taken out. One that is added behind
    /// them is flown next. Only the avionics need to know that, so it is not sent.
    #[serde(skip)]
    pub(super) has_ended: bool,
    /// Whether the plan goes on by itself at the end of that leg.
    pub sequence: Sequence,
    /// The final path of the loaded approach.
    pub final_path: Option<FinalPath>,
    /// Guidance along the leg, while there is a position.
    pub guidance: Option<GpsGuidance>,
    /// Vertical guidance of a satellite approach.
    pub glidepath: Option<GlidepathSignal>,
    /// The level at which the approach by satellite is flown.
    pub(super) service: ApproachService,
    /// Full-scale deviation that is held whatever the phase of flight is, nautical miles.
    pub scale_nm: Option<f64>,
    /// The lines of its legs, which are worked out again by whoever is sent it.
    #[serde(skip)]
    pub(super) kept: KeptLines,
}

impl Navigation {
    /// That of `source` where these navigators are `fitted`, with no plan and nothing to fly
    /// to.
    pub(super) fn of(source: PlanSource, fitted: Navigators) -> Self {
        Self {
            source,
            flies_procedures: match source {
                PlanSource::Navigator => true,
                PlanSource::Internal => fitted.own_procedures == OwnProcedures::All,
            },
            final_course_only: source == PlanSource::Internal
                && fitted.own_procedures == OwnProcedures::FinalCourse,
            ..Self::default()
        }
    }

    /// The same without a plan and with nothing to fly to.
    #[must_use]
    pub fn emptied(&self) -> Self {
        Self {
            source: self.source,
            flies_procedures: self.flies_procedures,
            final_course_only: self.final_course_only,
            ..Self::default()
        }
    }

    /// The course held through the active point instead of flying on from it, degrees
    /// magnetic.
    #[must_use]
    pub const fn obs_deg(&self) -> Option<f64> {
        match self.sequence {
            Sequence::Held(course) => Some(course),
            Sequence::Running | Sequence::Stopped | Sequence::Suspended | Sequence::Beyond => None,
        }
    }

    /// The plan waits for the pilot, or for an altitude: it has been stopped, or the active
    /// leg is one that does not go over to the next at a place.
    #[must_use]
    pub fn is_suspended(&self) -> bool {
        match self.sequence {
            Sequence::Stopped | Sequence::Suspended | Sequence::Beyond => true,
            Sequence::Held(_) => false,
            Sequence::Running => self.waits_on_leg(),
        }
    }

    fn waits_on_leg(&self) -> bool {
        let Some((leg, flown)) = self.leg.as_ref().zip(self.flown.as_ref()) else {
            return false;
        };
        match leg.to.leg().end() {
            // Published to be flown round once.
            End::Fix if leg.to.is_hold() => false,
            _ if leg.to.is_hold() => flown.is_holding() && !flown.is_leaving(),
            End::Altitude(_) => true,
            _ => flown.waits_for_crew(leg.to.leg()),
        }
    }

    /// The aircraft goes round in a hold.
    /// The aircraft is actively flying inside the holding pattern.
    #[must_use]
    pub fn is_holding(&self) -> bool {
        self.flown.as_ref().is_some_and(Flown::is_holding)
    }

    /// The aircraft that holds has begun to turn inbound, and comes back to the fix.
    pub(in crate::suite) fn is_turning_back(&self) -> bool {
        self.flown.as_ref().is_some_and(Flown::is_turning_back)
    }

    /// The active leg ends at a place.
    pub(super) fn ends_at_a_place(&self) -> bool {
        self.leg
            .as_ref()
            .is_some_and(|leg| leg.to.place().is_some())
    }

    /// A course can be held through the end of the active leg.
    #[must_use]
    pub fn takes_a_course(&self) -> bool {
        let leg = self.leg.as_ref();
        leg.is_some_and(|leg| leg.to.takes_a_course())
    }

    /// Makes `leg` the active one, from which the plan goes on by itself.
    pub(super) fn begin(&mut self, leg: ActiveLeg) {
        let is_plans = matches!(leg.kind, LegKind::Plan(_));
        self.parallel = self.parallel.filter(|_| is_plans);
        self.sequence = self.sequence.after(SequenceEvent::NewLeg);
        self.leg = Some(leg);
        self.flown = None;
        self.holds_there = None;
        self.leaves_hold = false;
        self.goes_missed = false;
        self.has_ended = false;
        self.renew_service();
    }

    /// Makes `leg`, which begins as the active one does, the active one behind a change of the
    /// plan. Its line is drawn again only where it leads elsewhere.
    pub(super) fn go_on_along(&mut self, leg: ActiveLeg) {
        let is_there = |was: &ActiveLeg| was.to.leads_as(&leg.to);
        let stays = self.leg.as_ref().is_some_and(is_there);
        self.flown = self.flown.take().filter(|_| stays);
        if let Some(flown) = &mut self.flown {
            flown.plan_again();
        }
        self.leg = Some(leg);
    }

    /// Leaves the plan with nothing to fly to.
    pub(super) fn stop(&mut self) {
        self.leg = None;
        self.flown = None;
        self.holds_there = None;
        self.parallel = None;
        self.goes_missed = false;
    }

    /// All legs of the plan are flown. Nothing is flown to until there is another behind them.
    pub(super) fn end(&mut self) {
        self.stop();
        self.has_ended = !self.plan.legs.is_empty();
    }

    /// Index in the plan of the active leg.
    #[must_use]
    pub fn active_index(&self) -> Option<usize> {
        match self.leg.as_ref()?.kind {
            LegKind::Plan(index) | LegKind::DirectToPlan(index) | LegKind::Vectors(index) => {
                Some(index)
            }
            LegKind::DirectTo => None,
        }
    }

    /// Index in the plan of the leg that follows the active one.
    #[must_use]
    pub fn next_index(&self) -> Option<usize> {
        let index = self.active_index()?;
        let active = &self.leg.as_ref()?.to;
        // The way to a hold can be another than the plan has. The hold itself follows, but not
        // where the crew comes in on the final course.
        let is_ahead = !active.is_hold() && !self.on_vectors();
        if is_ahead && self.plan.legs.get(index).is_some_and(PlanLeg::is_hold) {
            return Some(index);
        }
        // A course beside the plan passes the waypoint itself.
        let own = self
            .plan
            .legs
            .get(index)
            .filter(|_| self.parallel.is_some());
        self.index_behind(index, own.unwrap_or(active).ends_at())
    }

    /// Index in the plan of the leg that follows the one at `index`, which ends at `end`: a
    /// leg that ends there too leads nowhere, unless it is a hold.
    pub(super) fn index_behind(&self, index: usize, end: Option<&NavPoint>) -> Option<usize> {
        let mut behind = self.plan.legs.iter().enumerate().skip(index + 1);
        let is_new = |leg: &PlanLeg| {
            let ends = end.zip(leg.ends_at());
            leg.is_hold() || ends.is_none_or(|(a, b)| !is_at(a, b))
        };
        behind.find(|(_, leg)| is_new(leg)).map(|(index, _)| index)
    }

    /// The plan's leg `index` as it is flown.
    pub(super) fn leg_at(&self, index: usize) -> Option<PlanLeg> {
        let leg = self.plan.legs.get(index)?;
        // Where a plan or a procedure begins there is still a way to its first fix.
        let leg = match leg.leg().path() {
            Path::Start => leg.straight()?,
            _ => leg.clone(),
        };
        Some(self.moved_beside(index, leg))
    }

    /// The final segment of the approach is flown, or the way in to its beginning. A course
    /// reversal at the final approach fix is no part of either until it has turned inbound.
    pub(super) fn on_final(&self) -> bool {
        let index = self.active_index();
        index.is_some_and(|index| self.plan.is_fixed(index)) && !self.is_before_reversal()
    }

    /// The final approach fix is behind and the missed approach point ahead.
    pub(in crate::suite) fn past_final_fix(&self) -> bool {
        let to = self.leg.as_ref().map(|leg| leg.to.role());
        self.on_final() && to != Some(FixRole::Final)
    }

    /// The final approach fix is behind, and so may the whole approach be.
    #[must_use]
    pub fn is_behind_final_fix(&self) -> bool {
        self.past_final_fix() || self.on_missed()
    }

    /// The final course is being flown to from vectors.
    #[must_use]
    pub fn on_vectors(&self) -> bool {
        let kind = self.leg.as_ref().map(|leg| leg.kind);
        matches!(kind, Some(LegKind::Vectors(_)))
    }

    /// The approach is being flown: the active leg ends at one of its points.
    #[must_use]
    pub fn approach_active(&self) -> bool {
        let leg = self.leg.as_ref();
        leg.is_some_and(|leg| leg.to.origin == PointOrigin::Procedure(ProcedureKind::Approach))
    }

    /// The missed approach is being flown.
    pub(in crate::suite) fn on_missed(&self) -> bool {
        let leg = self.leg.as_ref();
        leg.is_some_and(|leg| leg.to.role().is_missed())
    }

    /// The crew has chosen the missed approach, and the approach is flown to its point first.
    #[must_use]
    pub const fn goes_missed(&self) -> bool {
        self.goes_missed
    }

    /// An approach is being flown, and its missed approach is still ahead.
    pub(super) fn has_missed_ahead(&self) -> bool {
        self.approach_active()
            && !self.on_missed()
            && self.ahead().iter().any(|leg| leg.role().is_missed())
    }

    /// The approach in the plan.
    #[must_use]
    pub fn approach(&self) -> Option<&LoadedProcedure> {
        self.plan.procedure(ProcedureKind::Approach)
    }

    /// The guidance the approach gives now, once its final segment is being flown to.
    #[must_use]
    pub fn approach_guidance(&self) -> Option<ApproachGuidance> {
        if !self.flies_procedures {
            return None;
        }
        self.on_final()
            .then(|| self.approach().map(|loaded| loaded.guidance))
            .flatten()
    }

    /// The legs still to be flown, from the active one on.
    #[must_use]
    pub fn ahead(&self) -> &[PlanLeg] {
        self.active_index()
            .and_then(|index| self.plan.legs.get(index..))
            .unwrap_or_default()
    }

    /// Place in [`Self::ahead`] of the leg the flight ends with: that to the missed approach
    /// point while an approach leads to it, else the last.
    #[must_use]
    pub fn landing(&self) -> Option<usize> {
        let ahead = self.ahead();
        let missed = |leg: &PlanLeg| leg.role() == FixRole::MissedApproachPoint;
        ahead
            .iter()
            .position(missed)
            .or_else(|| ahead.len().checked_sub(1))
    }

    /// Makes the plan's leg `index` active. One that begins at no fix begins `here`.
    pub(super) fn fly_leg(&mut self, index: usize, here: Option<LatLon>) {
        let Some(to) = self.leg_at(index) else {
            self.stop();
            return;
        };
        let before = index
            .checked_sub(1)
            .and_then(|before| self.plan.legs.get(before)?.ends_at());
        let from_ident = before.map_or_else(String::new, |point| point.ident.to_string());
        let beside = self.beside(index);
        self.parallel = self.parallel.filter(|_| beside.is_some());
        let from = match to.leg().path() {
            _ if beside.is_some() => beside.map(|[begin, _]| begin),
            Path::Start | Path::Track | Path::Arc { .. } => {
                before.map(|point| point.at).or(here).or(to.place())
            }
            _ => None,
        };
        self.begin(ActiveLeg {
            kind: LegKind::Plan(index),
            from,
            from_ident,
            to,
        });
    }

    /// Flies direct to `to` from `here`; a point of the plan is rejoined there.
    pub(super) fn fly_direct(&mut self, to: PlanLeg, plan_index: Option<usize>, here: LatLon) {
        self.begin(ActiveLeg {
            kind: plan_index.map_or(LegKind::DirectTo, LegKind::DirectToPlan),
            from: Some(here),
            from_ident: String::new(),
            to,
        });
    }
}
