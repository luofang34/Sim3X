//! Guidance along the active leg, and the change from one leg to the next.

use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::earth::{LatLon, wrap_180, wrap_360};
use crate::legs::{Begin, Path, Side, Steer};
use crate::navdata::ApproachGuidance;
use crate::sensed::GpsFix;
use crate::suite::afcs::BANKED_IN_S;

use super::scale::Scaling;
use super::sequence::SequenceEvent;
use super::{Aboard, Navigation, PlanLeg, Sequence};

/// Slowest ground speed a time is worked out at, knots.
const MIN_GROUND_SPEED_KT: f64 = 15.0;

/// How long a way of `nm` takes with this speed over the ground, seconds. None for an aircraft that
/// is hardly under way.
#[must_use]
pub fn enroute_s(nm: f64, ground_speed_kt: f64) -> Option<f64> {
    (ground_speed_kt > MIN_GROUND_SPEED_KT).then_some(nm / ground_speed_kt * 3_600.0)
}

/// The phase of flight, which sets the deviation scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FlightPhase {
    /// Between terminal areas.
    #[default]
    Enroute,
    /// Within 30 nautical miles of an airport of the plan.
    Terminal,
    /// On an approach leg.
    Approach,
    /// Far from any airport.
    Oceanic,
}

impl FlightPhase {
    /// Full-scale deviation of the display's own receiver, nautical miles.
    #[must_use]
    pub const fn full_scale_nm(self) -> f64 {
        match self {
            Self::Enroute | Self::Oceanic => 5.0,
            Self::Terminal => 1.25,
            Self::Approach => 0.25,
        }
    }
}

/// The pilot's choice of deviation scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CdiScale {
    /// The phase of flight sets it.
    #[default]
    Auto,
    /// The scale of one phase, held.
    Fixed(FlightPhase),
}

/// When a leg gives way to the next.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Transition {
    /// Early enough to turn onto the next leg.
    #[default]
    Auto,
    /// Within this distance of the point, nautical miles.
    Distance(f64),
}

/// A heading to fly.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeadingToFly {
    /// True, degrees.
    pub deg: f64,
    /// The side to turn to, while the turn onto it is flown.
    pub turn: Option<Side>,
}

/// Guidance along the active leg.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GpsGuidance {
    /// The true course the crew is shown and is to steer, degrees: in the turn from one leg
    /// to the next that of the leg it leads onto, and on a leg without a line its heading.
    pub shown_deg: f64,
    /// The heading to fly on a leg without a line, where the wind may carry the aircraft.
    pub heading: Option<HeadingToFly>,
    /// Distance right of the line, nautical miles; none without a line.
    pub across_nm: Option<f64>,
    /// The true course of the line where the aircraft is, degrees: on an arc its tangent.
    pub course_deg: f64,
    /// Radius of the bend of the line where a bank that begins now has come about, nautical
    /// miles, positive to the right; none where it is straight.
    pub bend_nm: Option<f64>,
    /// Distance to the fix of the leg, or from it where the leg begins there, nautical miles:
    /// round an arc as it is flown. None where the leg has no fix.
    pub distance_nm: Option<f64>,
    /// True bearing of that fix, degrees.
    pub bearing_deg: Option<f64>,
    /// Distance to the first place ahead at which a leg ends, nautical miles: this one, or
    /// where it ends at none, one behind it.
    pub ahead_nm: Option<f64>,
    /// Time to the fix the leg ends at, seconds, at the present ground speed.
    pub ete_s: Option<f64>,
    /// The end of the leg lies ahead, and so does the fix if it has one.
    pub to: bool,
    /// The phase of flight.
    pub phase: FlightPhase,
    /// Full-scale deviation, nautical miles.
    pub full_scale_nm: f64,
}

/// Where the aircraft is about the active leg.
struct About {
    shown_deg: f64,
    heading: Option<HeadingToFly>,
    across_nm: Option<f64>,
    course_deg: f64,
    bend_nm: Option<f64>,
    distance_nm: Option<f64>,
    to: bool,
}

/// How a receiver guides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Habits {
    pub(super) scaling: Scaling,
    pub(super) transition: Transition,
    /// The nearest airport, for one that tells the oceans from the land.
    pub(super) airport: Option<LatLon>,
}

impl Navigation {
    /// Follows the aircraft along the plan.
    pub(super) fn step(&mut self, fix: Option<&GpsFix>, aboard: Aboard<'_>, habits: Habits) {
        let Some(fix) = fix else {
            self.guidance = None;
            self.glidepath = None;
            self.follow_service(None);
            return;
        };
        // One leg can be shorter than the turn onto it, so several may pass in a step.
        for _ in 0..self.plan.legs.len().max(1) {
            let phase = self.phase(fix, habits);
            // Far off the line its end has not been flown over, only drawn level with.
            let near_nm = (habits.scaling.step(phase).full_scale_nm() * 2.0).max(1.0);
            let is_held = self.obs_deg().is_some();
            let over = (!is_held).then(|| self.follow(fix, aboard, near_nm));
            let full_scale_nm = self.full_scale_nm(fix.at, habits.scaling, phase);
            self.guidance = self.guide(fix, aboard.flight.variation_deg, (phase, full_scale_nm));
            if !self.sequence(over.flatten(), (fix, aboard), habits.transition) {
                break;
            }
        }
        self.follow_service(Some(fix));
        self.glidepath = self.vertical(fix);
    }

    /// Guidance in a `phase`, with the full scale of the needle.
    fn guide(
        &self,
        fix: &GpsFix,
        variation: f64,
        (phase, full_scale_nm): (FlightPhase, f64),
    ) -> Option<GpsGuidance> {
        let leg = &self.leg.as_ref()?.to;
        let about = match self.obs_deg() {
            Some(held) => about_course(leg.point()?.at, wrap_360(held + variation), fix.at),
            None => {
                let on_leg = self.about_leg(leg, fix);
                on_leg.or_else(|| self.about_end(leg, fix.at))?
            }
        };
        let to_end = about.distance_nm.filter(|_| leg.ends_at().is_some());
        Some(GpsGuidance {
            shown_deg: about.shown_deg,
            heading: about.heading,
            across_nm: about.across_nm,
            course_deg: about.course_deg,
            bend_nm: about.bend_nm,
            distance_nm: about.distance_nm,
            bearing_deg: leg.point().map(|point| fix.at.course_deg(point.at)),
            ahead_nm: to_end.or_else(|| self.next_place_nm(fix.at)),
            ete_s: to_end.and_then(|nm| enroute_s(nm, fix.ground_speed_kt)),
            to: about.to,
            phase,
            full_scale_nm: self.scale_nm.unwrap_or(full_scale_nm),
        })
    }

    /// Straight from `here` to the first known end of the legs from the active one on.
    fn next_place_nm(&self, here: LatLon) -> Option<f64> {
        let place = self.ahead().iter().find_map(PlanLeg::known_end)?;
        Some(here.distance_nm(place))
    }

    /// Where the aircraft is about the line of `leg`, or on the way that has none.
    fn about_leg(&self, leg: &PlanLeg, fix: &GpsFix) -> Option<About> {
        let here = fix.at;
        let flown = self.flown.as_ref()?;
        let to_go_nm = flown.to_go_nm(here);
        let is_arc = matches!(leg.leg().path(), Path::Arc { .. });
        let straight_nm = leg.point().map(|point| here.distance_nm(point.at));
        let distance_nm = if is_arc {
            Some(to_go_nm.abs())
        } else {
            straight_nm
        };
        // The fix of some legs is where they begin.
        let is_from = leg.point().is_some() && leg.ends_at().is_none();
        let to = !is_from && to_go_nm > 0.0;
        Some(match flown.steer(leg.leg(), here)? {
            Steer::Along(line) => About {
                shown_deg: flown.shown_deg(here)?,
                heading: None,
                across_nm: Some(line.across_nm),
                course_deg: line.course_deg,
                bend_nm: flown.radius_ahead_nm(here, fix.ground_speed_kt * BANKED_IN_S / 3_600.0),
                distance_nm,
                to,
            },
            Steer::Heading { deg, turn } => About {
                shown_deg: deg,
                heading: Some(HeadingToFly { deg, turn }),
                across_nm: None,
                course_deg: deg,
                bend_nm: None,
                distance_nm,
                to,
            },
        })
    }

    /// Where the aircraft is about the end of a `leg` without a length, which goes straight
    /// on as it was come to.
    fn about_end(&self, leg: &PlanLeg, here: LatLon) -> Option<About> {
        let course_deg = self.flown.as_ref()?.row().next.course_deg;
        Some(about_course(leg.place()?, course_deg, here))
    }

    /// The needle is off its stop, and the end of the active leg ahead or not, as in `to`.
    fn is_on_course(&self, to: bool) -> bool {
        self.guidance.is_some_and(|guidance| {
            let is_near = |nm: f64| nm.abs() <= guidance.full_scale_nm;
            guidance.to == to && guidance.across_nm.is_some_and(is_near)
        })
    }

    /// The missed approach point lies behind on the final course, however far: also where the
    /// crew chose its leg from there. A crew that has chosen the missed approach does not wait
    /// for the course: the point can have been passed far beside it without a position.
    fn is_beyond_the_point(&self) -> bool {
        let is_behind = self.guidance.is_some_and(|guidance| !guidance.to);
        self.waits_at_end() && (self.is_on_course(false) || (self.goes_missed && is_behind))
    }

    /// Starts the next leg when it is time to: when the active one is `over`, or before its
    /// end. Says whether it did.
    fn sequence(
        &mut self,
        over: Option<Begin>,
        here: (&GpsFix, Aboard<'_>),
        transition: Transition,
    ) -> bool {
        if self.sequence == Sequence::Beyond && self.is_on_course(true) {
            self.change_sequence(SequenceEvent::CameBefore);
        }
        let is_running = self.sequence == Sequence::Running;
        let (fix, aboard) = here;
        let joined = is_running.then(|| self.leg_joined(fix, &self.pace(fix, aboard)));
        if let Some(next) = joined.flatten() {
            self.go_on(next, None, here);
            return true;
        }
        let ahead_nm = self.guidance.and_then(|guidance| guidance.ahead_nm);
        // A hold begins at its fix too, and is over only once it has been flown round.
        let goes_round = self.leg.as_ref().is_some_and(|leg| leg.to.is_hold());
        let left_nm = ahead_nm.filter(|_| self.ends_at_a_place() && !goes_round);
        let lead_nm = self.lead_nm(transition, here);
        let is_short = left_nm.is_none_or(|left_nm| left_nm > lead_nm);
        if over.is_none() && is_short && !self.is_beyond_the_point() {
            return false;
        }
        if self.waits_at_end() && !self.goes_missed {
            self.sequence = self.sequence.after(SequenceEvent::ReachedMissedApproach);
            return false;
        }
        if is_running && self.hold_there(over, here) {
            return true;
        }
        let is_end = self.ends_beside();
        let last = self.active_index().filter(|_| is_end);
        let Some(next) = self.next_index().or(last).filter(|_| is_running) else {
            return false;
        };
        // Straight lines meet at the point itself, whatever way the aircraft comes to it, and
        // from beside the plan its course is met again.
        let over = over.filter(|_| self.flies_procedures && !is_end);
        if is_end {
            self.parallel = None;
        }
        self.go_on(next, over, here);
        true
    }

    /// Distances and times to the ends of the legs from the active one on, nautical miles
    /// and seconds: along that to the first, and along the plan from there. None for a leg
    /// that has no length before it is flown, and from the first of the plan's legs `unflown`
    /// on: nobody knows how long the way past one is.
    #[must_use]
    pub fn cumulative(
        &self,
        ground_speed_kt: f64,
        unflown: &[usize],
    ) -> Vec<Option<(f64, Option<f64>)>> {
        let Some(guidance) = self.guidance else {
            return Vec::new();
        };
        let figures = self.plan.figures();
        let ahead = self.ahead().iter().rev().zip(figures.iter().rev());
        let mut to_first_nm = guidance.ahead_nm;
        let mut sum = 0.0;
        let legs = self.active_index().into_iter().flat_map(|active| active..);
        let mut is_known = true;
        ahead
            .rev()
            .zip(legs)
            .map(|((leg, figures), index)| {
                is_known &= !unflown.contains(&index);
                if !is_known {
                    return None;
                }
                sum += match to_first_nm {
                    Some(_) if leg.known_end().is_some() => to_first_nm.take()?,
                    Some(_) => return None,
                    None => figures.nm?,
                };
                Some((sum, enroute_s(sum, ground_speed_kt)))
            })
            .collect()
    }

    /// The annunciation of the phase or approach guidance under the course needle.
    #[must_use]
    pub fn phase_label(&self) -> &'static str {
        match self.sequence {
            Sequence::Held(_) => "OBS",
            _ if self.is_suspended() => "SUSP",
            _ => self.phase_name(),
        }
    }

    /// The phase of flight or the approach guidance itself, whatever holds the sequence.
    #[must_use]
    pub fn phase_name(&self) -> &'static str {
        match (self.guidance.map(|g| g.phase), self.approach_guidance()) {
            (Some(FlightPhase::Approach), Some(_)) if !self.is_as_published() => "LNAV",
            (Some(FlightPhase::Approach), Some(guidance)) => match guidance {
                ApproachGuidance::Lpv => "LPV",
                ApproachGuidance::Lp => "LP",
                ApproachGuidance::LpPlusV => "LP+V",
                ApproachGuidance::LnavVnav => "L/VNAV",
                ApproachGuidance::LnavPlusV => "LNAV+V",
                ApproachGuidance::Lnav => "LNAV",
                _ => "APR",
            },
            (Some(FlightPhase::Approach), None) => "APR",
            (Some(FlightPhase::Terminal), _) => "TERM",
            (Some(FlightPhase::Enroute), _) => "ENR",
            (Some(FlightPhase::Oceanic), _) => "OCN",
            (None, _) => "",
        }
    }
}

/// Where the aircraft at `here` is about the course `deg` through the place `to`.
fn about_course(to: LatLon, deg: f64, here: LatLon) -> About {
    About {
        shown_deg: deg,
        heading: None,
        across_nm: Some(here.about(to, deg).across_nm),
        course_deg: deg,
        bend_nm: None,
        distance_nm: Some(here.distance_nm(to)),
        to: wrap_180(here.course_deg(to) - deg).abs() <= 90.0,
    }
}
