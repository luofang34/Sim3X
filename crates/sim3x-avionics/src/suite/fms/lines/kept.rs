//! The lines of the legs that are not flown now, which stay from step to step.
//!
//! Each of them takes a while to work out, and several pages and the guidance ask for all of
//! them in every step.

use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::legs::{Begin, Pace, Wind};
use crate::suite::fms::{ActiveLeg, FlightPlan, Navigation, ParallelTrack};

use super::LegLine;

/// The lines are worked out again when the true airspeed has become another one by this, knots.
/// It is never quite the same, and all turns ahead are as wide as it is.
const AIRSPEED_KT: f64 = 1.0;
/// And when the wind has, as an arrow, knots.
const WIND_KT: f64 = 1.0;
/// And when the climb has, feet in a nautical mile.
const CLIMB_FT_NM: f64 = 10.0;

/// The aircraft for which lines are worked out.
#[derive(Debug, Clone, Copy)]
pub(super) struct Flight {
    /// There is no way along the leg that is flown.
    pub(super) is_unflown: bool,
    /// It is fast enough to fly the turns ahead, so they are as wide as at its own pace.
    pub(super) is_fast: bool,
    /// The bank its autopilot flies at most, degrees.
    pub(super) bank_deg: f64,
    /// How fast it flies, and how its turns are planned.
    pub(super) pace: Pace,
}

/// The lines of the legs before the one that is flown and of those behind it, with all that they
/// were worked out from.
#[derive(Debug)]
pub(super) struct Others {
    plan: FlightPlan,
    leg: Option<ActiveLeg>,
    parallel: Option<ParallelTrack>,
    flies_procedures: bool,
    /// How the leg behind the one that is flown is come to.
    next: Option<Begin>,
    flight: Flight,
    pub(super) before: Vec<LegLine>,
    pub(super) behind: Vec<LegLine>,
}

/// Those that were worked out last. They are nothing that a navigator has: one without them works
/// them out again, and is the same.
#[derive(Debug, Clone, Default)]
pub(in crate::suite::fms) struct KeptLines(Option<Arc<Others>>);

impl PartialEq for KeptLines {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Flight {
    /// Whether the lines that were worked out for `self` can stay for `now`.
    fn stays(&self, now: &Self) -> bool {
        let (then, pace) = (&self.pace, &now.pace);
        let is_same = (self.is_unflown, self.is_fast, self.bank_deg)
            == (now.is_unflown, now.is_fast, now.bank_deg);
        is_same
            && (then.airspeed_kt - pace.airspeed_kt).abs() < AIRSPEED_KT
            && between(then.wind, pace.wind) < WIND_KT
            && (then.climb_ft_nm - pace.climb_ft_nm).abs() < CLIMB_FT_NM
    }
}

/// How far the arrows of two winds are apart, knots.
fn between(one: Wind, other: Wind) -> f64 {
    let arrow = |wind: Wind| {
        let from = wind.from_deg.to_radians();
        [wind.kt * libm::sin(from), wind.kt * libm::cos(from)]
    };
    let ([east, north], [to_east, to_north]) = (arrow(one), arrow(other));
    libm::hypot(to_east - east, to_north - north)
}

impl Others {
    pub(super) fn new(
        of: &Navigation,
        flight: Flight,
        [before, behind]: [Vec<LegLine>; 2],
    ) -> Self {
        Self {
            plan: of.plan.clone(),
            leg: of.leg.clone(),
            parallel: of.parallel,
            flies_procedures: of.flies_procedures,
            next: next(of),
            flight,
            before,
            behind,
        }
    }

    /// Whether they are the lines of the plan as `navigation` flies it now.
    fn fits(&self, navigation: &Navigation, flight: &Flight) -> bool {
        self.flight.stays(flight)
            && self.flies_procedures == navigation.flies_procedures
            && self.parallel == navigation.parallel
            && self.next == next(navigation)
            && self.leg == navigation.leg
            && self.plan == navigation.plan
    }
}

fn next(of: &Navigation) -> Option<Begin> {
    of.flown.as_ref().map(|flown| flown.row().next)
}

impl KeptLines {
    pub(super) fn new(lines: Arc<Others>) -> Self {
        Self(Some(lines))
    }

    /// They, if they are those of the plan as `navigation` flies it now.
    pub(super) fn of(&self, navigation: &Navigation, flight: &Flight) -> Option<Arc<Others>> {
        let kept = self.0.as_ref();
        kept.filter(|kept| kept.fits(navigation, flight)).cloned()
    }
}
