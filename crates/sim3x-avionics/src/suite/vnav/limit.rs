//! Where the external navigator gives no vertical path, by the messages of its guide
//! (190-02327-03, section 8, "Messages"). The display's own vertical navigation has no such
//! limits.

use core::slice;
use serde::{Deserialize, Serialize};

use crate::earth::wrap_180;
use crate::sensed::GpsFix;
use crate::suite::fms::{Fms, LegKind, PlanLeg, PlanSource};

/// Farthest from the line of the plan, nautical miles.
const FARTHEST_NM: f64 = 10.0;
/// Farthest from the course of the plan, degrees.
const STEEPEST_DEG: f64 = 70.0;

/// Why there is no vertical path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VnavLimit {
    /// A leg before the waypoint of the descent has no length to descend along, or cannot be
    /// flown.
    Leg,
    /// The aircraft is too far beside the plan.
    CrossTrack,
    /// It does not fly along the plan.
    TrackAngle,
    /// Its altitude is not known.
    Altitude,
    /// It flies beside the plan (navigator's guide, "Parallel Track").
    Parallel,
}

/// The waypoint a descent is meant for.
pub(super) struct Aim<'a> {
    pub(super) ident: &'a str,
    /// How far the end of the descent lies ahead is known: the waypoint is on the way, or has
    /// just been passed.
    pub(super) is_near: bool,
    /// Places in the plan of the legs that cannot be flown.
    pub(super) unflown: &'a [usize],
}

impl Aim<'_> {
    /// What keeps the navigator from giving a path there.
    pub(super) fn limit(
        &self,
        fms: &Fms,
        fix: &GpsFix,
        altitude_ft: Option<f64>,
    ) -> Option<VnavLimit> {
        if fms.source != PlanSource::Navigator {
            return None;
        }
        let ahead = match &fms.leg {
            Some(leg) if leg.kind == LegKind::DirectTo => slice::from_ref(&leg.to),
            _ => fms.ahead(),
        };
        let ends = |leg: &PlanLeg| leg.ends_at().is_some_and(|end| end.ident == self.ident);
        // A descent that ends behind a waypoint just passed ends on the leg being flown.
        let last = ahead.iter().position(ends);
        let last = last.or(self.is_near.then_some(0))?;
        let guidance = fms.guidance?;
        if altitude_ft.is_none() {
            return Some(VnavLimit::Altitude);
        }
        if fms.parallel().is_some() {
            return Some(VnavLimit::Parallel);
        }
        let ways = ahead.iter().take(last + 1);
        let is_unflown = |leg: usize| self.unflown.contains(&leg);
        let first = fms.active_index();
        let is_unflown = |at: usize| first.is_some_and(|first| is_unflown(first + at));
        if ways
            .enumerate()
            .any(|(at, leg)| !leg.has_length() || is_unflown(at))
        {
            return Some(VnavLimit::Leg);
        }
        if guidance.across_nm.is_some_and(|nm| nm.abs() > FARTHEST_NM) {
            return Some(VnavLimit::CrossTrack);
        }
        let beside_deg = wrap_180(fix.track_deg - guidance.course_deg).abs();
        (beside_deg > STEEPEST_DEG).then_some(VnavLimit::TrackAngle)
    }
}
