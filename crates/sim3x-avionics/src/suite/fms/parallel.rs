//! A course beside the plan: navigator's guide, "Parallel Track". Which corners it follows is from
//! the guide of another navigator (190-02046-01, "Parallel Track"), as is that a direct course ends
//! it.

use libm::cos;
use serde::{Deserialize, Serialize};

use crate::earth::{LatLon, wrap_180};
use crate::legs::{End, Path, Side};
use crate::navdata::ProcedureKind;
use crate::refusal::{PlanRefusal, Refusal};

use super::{FlightPlan, LegKind, Navigation, PlanLeg, PointOrigin};

/// How far beside the plan it can lie, nautical miles.
const REACH_NM: core::ops::RangeInclusive<f64> = 1.0..=99.0;
/// The greatest change of the course that it follows, degrees.
const MOST_TURN_DEG: f64 = 120.0;
/// A leg this short has no course of its own, nautical miles.
const NO_LENGTH_NM: f64 = 0.01;
/// Slowest ground speed a time is worked out at, knots.
const SLOWEST_KT: f64 = 15.0;

/// Why a course beside the plan cannot go on along the next leg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParallelLimit {
    /// That is no straight line from waypoint to waypoint.
    Leg,
    /// The plan turns there by more than it follows.
    Turn,
    /// That is one of an approach, behind the fix at which it begins.
    Approach,
}

/// Where a course beside the plan lies.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParallelTrack {
    /// On which side of the plan, as it is flown.
    pub side: Side,
    /// How far from it, nautical miles.
    pub nm: f64,
}

impl ParallelTrack {
    /// It is as far from the plan as such a course can be.
    pub(super) fn is_sound(&self) -> bool {
        REACH_NM.contains(&self.nm)
    }

    fn right_nm(self) -> f64 {
        self.side.sign() * self.nm
    }
}

impl FlightPlan {
    /// Where the leg `index` begins and ends, if it is a straight one of its own from waypoint to
    /// waypoint.
    fn straight(&self, index: usize) -> Option<[LatLon; 2]> {
        let leg = self.legs.get(index)?;
        // A procedure begins at a fix, to which the plan leads straight.
        let is_straight = matches!(leg.leg().path(), Path::Start | Path::Track);
        let is_line = is_straight && *leg.leg().end() == End::Fix;
        let from = self.legs.get(index.checked_sub(1)?)?.place()?;
        let line = [from, leg.place()?];
        let is_long = from.distance_nm(leg.place()?) > NO_LENGTH_NM;
        (is_line && is_long).then_some(line)
    }

    /// The same for one that is not of an approach.
    pub(super) fn line_of(&self, index: usize) -> Option<[LatLon; 2]> {
        self.straight(index)
            .filter(|_| !self.is_of_an_approach(index))
    }

    /// The same for one that can be flown beside. The last of these before an approach leads to
    /// the fix at which that begins (190-01004-03 Rev. P, chapter 17).
    fn line_beside(&self, index: usize) -> Option<[LatLon; 2]> {
        let leads_there = self.begin_of(ProcedureKind::Approach) == Some(index);
        self.straight(index)
            .filter(|_| leads_there || !self.is_of_an_approach(index))
    }

    fn is_of_an_approach(&self, index: usize) -> bool {
        let leg = self.legs.get(index);
        leg.is_some_and(|leg| leg.origin == PointOrigin::Procedure(ProcedureKind::Approach))
    }

    /// What keeps a course beside the plan from going on along the leg `index`. None also where
    /// only the turns leave no room for it.
    fn limit_beside(&self, index: usize) -> Option<ParallelLimit> {
        if self.line_beside(index).is_some() {
            let turns = self.turn_beside(index.checked_sub(1)?).is_some();
            (!turns).then_some(ParallelLimit::Turn)
        } else if self.is_of_an_approach(index) {
            Some(ParallelLimit::Approach)
        } else {
            Some(ParallelLimit::Leg)
        }
    }

    /// How far the course turns behind the leg `index`, degrees, where a course beside the plan
    /// follows it to the next leg.
    fn turn_beside(&self, index: usize) -> Option<f64> {
        let ([from, to], [_, next]) = (self.line_beside(index)?, self.line_beside(index + 1)?);
        let turn_deg = wrap_180(to.course_deg(next) - arriving_deg(from, to));
        Some(turn_deg).filter(|deg| deg.abs() <= MOST_TURN_DEG)
    }

    /// Where the course beside the leg `index` ends: in the corner with the next, or abeam.
    fn corner(&self, index: usize, track: ParallelTrack) -> Option<LatLon> {
        let [from, to] = self.line_beside(index)?;
        let half_deg = self.turn_beside(index).unwrap_or(0.0) / 2.0;
        let out_nm = track.right_nm() / cos(half_deg.to_radians());
        Some(to.moved(arriving_deg(from, to) + half_deg + 90.0, out_nm))
    }

    /// Where the course beside the leg `index` begins and ends. None where there is none: also
    /// where the turns before and behind the leg leave no room for it.
    fn beside(&self, index: usize, track: ParallelTrack) -> Option<[LatLon; 2]> {
        let [from, to] = self.line_beside(index)?;
        let course_deg = from.course_deg(to);
        let before = index.checked_sub(1);
        let before = before.filter(|before| self.turn_beside(*before).is_some());
        let begin = before.and_then(|before| self.corner(before, track));
        let begin = begin.unwrap_or_else(|| from.moved(course_deg + 90.0, track.right_nm()));
        let end = self.corner(index, track)?;
        let is_ahead = wrap_180(begin.course_deg(end) - course_deg).abs() < 90.0;
        is_ahead.then_some([begin, end])
    }
}

/// The course on which the line from `from` comes to `to`, degrees.
fn arriving_deg(from: LatLon, to: LatLon) -> f64 {
    to.course_deg(from) + 180.0
}

impl Navigation {
    /// The course beside the plan that is flown.
    #[must_use]
    pub const fn parallel(&self) -> Option<ParallelTrack> {
        self.parallel
    }

    /// Where the course beside the plan's leg `index` begins and ends, if one is flown and leads
    /// on to there from the active leg.
    pub(super) fn beside(&self, index: usize) -> Option<[LatLon; 2]> {
        let track = self.parallel?;
        let mut between = self.active_index()?..index;
        let is_ahead = between.start <= index;
        let leads_on = between
            .all(|at| self.plan.turn_beside(at).is_some() && self.plan.beside(at, track).is_some());
        self.plan
            .beside(index, track)
            .filter(|_| is_ahead && leads_on)
    }

    /// The course beside the plan goes along the plan's leg `index`: its waypoint is marked.
    #[must_use]
    pub fn is_beside(&self, index: usize) -> bool {
        self.beside(index).is_some()
    }

    /// The plan's leg `index`, moved to the course beside the plan.
    pub(super) fn moved_beside(&self, index: usize, mut leg: PlanLeg) -> PlanLeg {
        if let Some([_, at]) = self.beside(index)
            && let Some(point) = leg.point().cloned()
        {
            leg.lead_to(crate::navdata::NavPoint { at, ..point });
        }
        leg
    }

    /// Whether the aircraft could fly along `track` from the active leg on.
    #[must_use]
    pub fn could_fly_beside(&self, track: ParallelTrack) -> bool {
        let begins = |index| self.plan.beside(index, track).is_some();
        self.flies_procedures && track.is_sound() && self.leg_of_the_plan().is_some_and(begins)
    }

    /// The leg of the plan along which the aircraft flies, and not on a direct course.
    fn leg_of_the_plan(&self) -> Option<usize> {
        match self.leg.as_ref()?.kind {
            LegKind::Plan(index) => Some(index),
            _ => None,
        }
    }

    /// Flies beside the plan from the active leg on, or along the plan again.
    pub(super) fn fly_beside(&mut self, track: Option<ParallelTrack>) -> Result<(), Refusal> {
        if !self.flies_procedures {
            return Err(PlanRefusal::NavigatorOnly.into());
        }
        let Some(index) = self.leg_of_the_plan() else {
            return match track {
                Some(_) => Err(PlanRefusal::NoParallel.into()),
                None => Ok(()),
            };
        };
        if track.is_none() && self.parallel.is_none() {
            return Ok(());
        }
        let was = core::mem::replace(&mut self.parallel, track);
        if track.is_some() && self.beside(index).is_none() {
            self.parallel = was;
            return Err(PlanRefusal::NoParallel.into());
        }
        self.fly_leg(index, None);
        Ok(())
    }

    /// The course beside the plan ends with the active leg.
    pub(super) fn ends_beside(&self) -> bool {
        let next = self.next_index();
        self.parallel.is_some() && next.is_none_or(|next| self.beside(next).is_none())
    }

    /// Seconds until the course beside the plan ends, once that is no farther ahead than the plan
    /// lies beside: from there the crew comes back to it.
    #[must_use]
    pub fn parallel_ends_s(&self, ground_speed_kt: f64) -> Option<f64> {
        let track = self.parallel.filter(|_| self.ends_beside())?;
        let ahead_nm = self.guidance.filter(|now| now.to)?.ahead_nm?;
        let is_near = ahead_nm <= track.nm && ground_speed_kt > SLOWEST_KT;
        is_near.then_some(ahead_nm / ground_speed_kt * 3_600.0)
    }

    /// Why the course beside the plan ends with the active leg. None at the end of the plan.
    pub(super) fn parallel_ends_by(&self) -> Option<ParallelLimit> {
        self.plan.limit_beside(self.next_index()?)
    }
}
