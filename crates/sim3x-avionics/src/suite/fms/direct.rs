//! Flying direct to a point, and going back to the plan.

use alloc::string::String;

use crate::earth::{LatLon, wrap_360};
use crate::navdata::NavPoint;
use crate::refusal::Refusal;

use super::command::Here;
use super::sequence::SequenceEvent;
use super::{LegKind, Navigation, PlanLeg, PlanSource, Sequence};

/// How far a place is from the straight leg between two others, nautical miles: across from it,
/// and from its nearer end where the place lies before or behind it.
#[must_use]
pub fn off_leg_nm(at: LatLon, [from, to]: [LatLon; 2]) -> f64 {
    let place = at.about(from, from.course_deg(to));
    let length = from.distance_nm(to);
    let beyond = (place.along_nm - length).max(-place.along_nm).max(0.0);
    place.across_nm.abs() + beyond
}

impl Navigation {
    pub(super) fn direct_to(
        &mut self,
        point: NavPoint,
        course: Option<f64>,
        here: Here,
    ) -> Result<(), Refusal> {
        let at = here.at.ok_or(Refusal::NoPosition)?;
        let in_plan = self.place_of(&point);
        let to = in_plan.and_then(|index| self.plan.legs.get(index)?.straight());
        let to = to.unwrap_or_else(|| PlanLeg::to(point));
        // A course chosen by the pilot starts far enough back to be intercepted.
        let back = to.place().zip(course);
        let from = back.map_or(at, |(fix, magnetic)| start_of(fix, magnetic, here));
        self.fly_direct(to, in_plan, from);
        Ok(())
    }

    /// Which leg of the plan ends at `point`. Where the plan comes to it more than once, the
    /// next one from the active leg on.
    pub(super) fn place_of(&self, point: &NavPoint) -> Option<usize> {
        let active = self.active_index().unwrap_or(0);
        let legs = self.plan.legs.iter().enumerate();
        let mut there = legs.filter(|(_, leg)| {
            leg.ends_at()
                .is_some_and(|end| end.ident == point.ident && end.kind == point.kind)
        });
        let ahead = there.clone().find(|(index, _)| *index >= active);
        ahead.or_else(|| there.next()).map(|(index, _)| index)
    }

    /// Flies direct to the first place at which the plan's leg `index` or one behind it ends.
    /// None where there is none.
    pub(super) fn fly_direct_to_leg(&mut self, index: usize, here: LatLon) -> Option<()> {
        let mut legs = self.plan.legs.iter().enumerate().skip(index);
        let (index, to) = legs.find(|(_, leg)| leg.place().is_some())?;
        let to = to.straight()?;
        self.fly_direct(to, Some(index), here);
        Some(())
    }

    pub(super) fn cancel_direct(&mut self, here: Here) {
        // The external navigator goes to the nearest leg from every direct course (navigator's
        // guide, "Removing a Direct-To Course").
        let nearest = || self.nearest_leg(here.at, 0);
        let resume = match self.leg.as_ref().map(|leg| leg.kind) {
            Some(LegKind::DirectToPlan(index)) if self.source == PlanSource::Navigator => {
                nearest().or(Some(index))
            }
            Some(LegKind::DirectToPlan(index) | LegKind::Vectors(index)) => Some(index),
            Some(LegKind::DirectTo | LegKind::Plan(_)) => nearest(),
            None => return,
        };
        match resume {
            Some(index) => self.fly_leg(index, here.at),
            None => self.stop(),
        }
    }

    /// Goes on after a time in which nothing followed the aircraft: along the leg of the
    /// plan it is closest to, but along none that lay behind already.
    pub(super) fn resume(&mut self, here: Option<LatLon>) {
        self.sequence = Sequence::Running;
        if let Some(LegKind::Plan(index)) = self.leg.as_ref().map(|leg| leg.kind)
            && let Some(nearest) = self.nearest_leg(here, index.saturating_sub(1))
            && nearest != index
        {
            self.fly_leg(nearest, here);
        }
    }

    /// The leg of the plan the aircraft is closest to, of those from the point at `first`
    /// on. One of a missed approach is none, unless the missed approach is flown.
    fn nearest_leg(&self, here: Option<LatLon>, first: usize) -> Option<usize> {
        let here = here?;
        let on_missed = self.on_missed();
        let ends = self.plan.legs.iter().zip(self.plan.legs.iter().skip(1));
        ends.enumerate()
            .skip(first)
            .filter(|(_, (_, leg))| !leg.is_hold() && (on_missed || !leg.role().is_missed()))
            .filter_map(|(index, (a, b))| Some((index, a.place()?, b.place()?)))
            .map(|(index, from, to)| (index + 1, off_leg_nm(here, [from, to])))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    /// Holds the magnetic `course` through the active point.
    pub(super) fn hold_course(&mut self, course: f64) -> Result<(), Refusal> {
        if !self.takes_a_course() {
            return Err(Refusal::NoReference);
        }
        // It leads through the waypoint itself.
        self.fly_beside(None).ok();
        let hold = SequenceEvent::Hold(wrap_360(course));
        self.sequence = self.sequence.after(hold);
        Ok(())
    }

    /// Lets the pilot stop the plan or let it go on, and with it the turn onto the next leg.
    pub(super) fn change_sequence(&mut self, event: SequenceEvent) {
        self.sequence = self.sequence.after(event);
        if let Some(flown) = &mut self.flown {
            flown.plan_again();
        }
    }

    /// Stops the plan on the active leg. A hold is flown round and round.
    pub(super) fn suspend(&mut self) -> Result<(), Refusal> {
        self.leg.as_ref().ok_or(Refusal::NoReference)?;
        if !self.is_suspended() {
            self.change_sequence(SequenceEvent::Suspend);
        }
        Ok(())
    }

    /// Lets a plan go on that waits: out of a hold at its fix, on from the missed approach
    /// point or from a leg that ends at no place, or on along the leg it was stopped on.
    pub(super) fn fly_on(&mut self, here: Here) -> Result<(), Refusal> {
        if !self.is_suspended() {
            return Ok(());
        }
        let is_holding = self.is_holding();
        let is_stopped = matches!(self.sequence, Sequence::Stopped | Sequence::Beyond);
        if is_stopped && !is_holding {
            self.change_sequence(SequenceEvent::Resume);
            return Ok(());
        }
        let nothing = if self.waits_at_end() {
            Refusal::NoMissedApproach
        } else {
            Refusal::NoNextLeg
        };
        let next = self.next_index().ok_or(nothing)?;
        if is_holding {
            self.change_sequence(SequenceEvent::Resume);
            self.leaves_hold = true;
        } else {
            self.fly_leg(next, here.at);
        }
        Ok(())
    }

    /// The end of the active leg, a straight one, lies behind. The missed approach point is not
    /// passed: there the plan waits.
    fn is_passed(&self, here: Option<LatLon>) -> bool {
        let Some(leg) = self.leg.as_ref().filter(|_| !self.waits_at_end()) else {
            return false;
        };
        let ends = leg
            .from
            .zip(leg.to.place())
            .filter(|_| leg.to.takes_a_course());
        here.zip(ends).is_some_and(|(here, (from, to))| {
            here.about(from, from.course_deg(to)).along_nm > from.distance_nm(to)
        })
    }

    /// Lets the plan go on. The leg goes on along the course that was held, and the plan with
    /// the first one whose end is still ahead where that point already lies behind.
    pub(super) fn release_course(&mut self, here: Here) {
        let Some(held) = self.obs_deg() else {
            return;
        };
        self.sequence = self.sequence.after(SequenceEvent::Release);
        let past = self.guidance.is_some_and(|guidance| !guidance.to);
        if let Some(next) = self.next_index().filter(|_| past) {
            self.fly_leg(next, here.at);
            while self.is_passed(here.at)
                && let Some(next) = self.next_index()
            {
                self.fly_leg(next, here.at);
            }
            return;
        }
        if let Some(leg) = &mut self.leg
            && let Some(to) = leg.to.straight()
            && let Some(fix) = to.place()
        {
            leg.from = Some(start_of(fix, held, here));
            leg.from_ident = String::new();
            leg.to = to;
        }
        self.flown = None;
    }
}

/// Where a leg to `to` along the magnetic `course` starts: far enough back to be
/// intercepted from `here`.
fn start_of(to: LatLon, course: f64, here: Here) -> LatLon {
    let back = wrap_360(course + here.variation_deg + 180.0);
    let out = here.at.map_or(0.0, |at| at.distance_nm(to));
    to.moved(back, out.max(5.0) + 5.0)
}
