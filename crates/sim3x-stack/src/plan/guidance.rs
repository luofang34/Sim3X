//! The guidance along the plan as the navigator shows it, and what the needle of the display
//! follows of that unit.

use sim3x_avionics::Suite;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::suite::fms::{
    ActiveLeg, GpsGuidance, HoldOutbound, LegKind, Navigation, PlanLeg,
};
use sim3x_avionics::suite::nav::NavSource;
use sim3x_lines::{Direction, Miles, Seconds};
use sim3x_navigator::{
    CourseSource, Destination, Guidance, HoldLeg, HoldProgress, Leg, LegBegin, LegPoint, Sequence,
    SharedPlans, Stop, ToFrom,
};

use super::fixes::fix_at;
use super::{course, ident, point_name};
use crate::Stack;
use crate::stations::cut;

impl Stack {
    /// What the navigator is to be told of the leg of its plan that is flown, which `suite` has.
    /// None without the unit and without a leg.
    #[must_use]
    pub fn leg(&self, suite: &Suite) -> Option<Leg> {
        self.navigator()?;
        let flown = &suite.fms.navigator.flown;
        let leg = flown.leg.as_ref()?;
        let point = |leg: &PlanLeg, place: Option<usize>| {
            let behind = place.and_then(|place| place.checked_add(1));
            LegPoint {
                ident: ident(
                    leg,
                    behind.and_then(|next| flown.plan.legs.get(next)),
                    suite,
                ),
                fix: place.and_then(|place| fix_at(&flown.plan, place)),
                course: course(leg),
            }
        };
        let next = flown.next_leg();
        let hold = flown
            .hold_outbound(suite.sensed.navigator.fix.as_ref())
            .and_then(hold_progress);
        Some(Leg {
            begin: begin(leg),
            to: point(&leg.to, flown.active_index()),
            next: next.map(|next| point(&next, flown.next_index())),
            sequence: sequence(flown, suite),
            guidance: flown.guidance.and_then(|now| guidance(&now, flown, suite)),
            hold,
        })
    }

    /// What the display has for the navigator of the plan that its own receiver flies. It says
    /// nothing before it has started.
    #[must_use]
    pub fn shared_plans(&self, suite: &Suite) -> SharedPlans {
        if !suite.status.display.is_on() || !suite.fms.reaches_navigator() {
            SharedPlans::Silent
        } else if suite.fms.offers_plan() {
            SharedPlans::Offered
        } else {
            SharedPlans::InStep
        }
    }

    /// What the needle of the display follows of the navigator: its plan, its receiver, or
    /// nothing.
    #[must_use]
    pub fn course_source(&self, suite: &Suite) -> Option<CourseSource> {
        self.navigator()?;
        Some(match suite.navigator_needle()? {
            NavSource::Gps => CourseSource::Gps,
            NavSource::Vloc(_) => CourseSource::Receiver,
        })
    }
}

fn begin(leg: &ActiveLeg) -> LegBegin {
    if matches!(leg.kind, LegKind::DirectTo | LegKind::DirectToPlan(_)) {
        return LegBegin::Direct;
    }
    let from = point_name(&leg.from_ident);
    if from.is_empty() {
        LegBegin::Nowhere
    } else {
        LegBegin::At(from)
    }
}

/// Whether the plan goes on by itself, and how the crew can stop it: as at the display.
fn sequence(flown: &Navigation, suite: &Suite) -> Sequence {
    if flown.is_suspended() {
        return Sequence::Waits;
    }
    let held = flown.obs_deg();
    if let Some(course) = held.and_then(|deg| direction(deg + suite.flight.variation_deg)) {
        return Sequence::Held(course);
    }
    Sequence::Runs(if !flown.takes_a_course() {
        Some(Stop::Waiting)
    } else if flown.on_vectors() {
        None
    } else {
        Some(Stop::Course)
    })
}

fn guidance(now: &GpsGuidance, flown: &Navigation, suite: &Suite) -> Option<Guidance> {
    let is_there = now.distance_nm.is_some() || now.across_nm.is_some();
    Some(Guidance {
        phase: cut(flown.unit_phase_name()),
        track: direction(now.shown_deg)?,
        needle: now
            .across_nm
            .map(|across_nm| -across_nm / now.full_scale_nm),
        across_nm: now.across_nm,
        to_from: is_there.then_some(if now.to { ToFrom::To } else { ToFrom::From }),
        bearing: now.bearing_deg.and_then(direction),
        distance: now.distance_nm.and_then(miles),
        enroute: now.ete_s.and_then(seconds),
        destination: destination(flown, suite),
    })
}

/// The end of the plan. None where a leg on the way there cannot be flown: nobody knows how long
/// the way is.
fn destination(flown: &Navigation, suite: &Suite) -> Option<Destination> {
    let ground_kt = suite.sensed.navigator.fix.as_ref()?.ground_speed_kt;
    let ends = flown.cumulative(ground_kt, &suite.unflown_legs(flown));
    let (nm, ete_s) = ends.get(flown.landing()?).copied().flatten()?;
    Some(Destination {
        distance: miles(nm)?,
        enroute: ete_s.and_then(seconds),
    })
}

fn direction(deg: f64) -> Option<Direction> {
    Direction::new(wrap_360(deg)).ok()
}

fn miles(nm: f64) -> Option<Miles> {
    Miles::new(nm).ok()
}

fn hold_progress(outbound: HoldOutbound) -> Option<HoldProgress> {
    Some(match outbound {
        HoldOutbound::Time {
            is_outbound,
            target_s,
        } => HoldProgress {
            is_outbound,
            leg: HoldLeg::Time(seconds(target_s)?),
        },
        HoldOutbound::Distance {
            is_outbound,
            flown_nm,
            target_nm,
        } => HoldProgress {
            is_outbound,
            leg: HoldLeg::Distance {
                flown: miles(flown_nm)?,
                target: miles(target_nm)?,
            },
        },
    })
}

fn seconds(s: f64) -> Option<Seconds> {
    Seconds::new(s).ok()
}
