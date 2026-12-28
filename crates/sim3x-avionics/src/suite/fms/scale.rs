//! The phase of the flight and the full scale of the course needle.
//!
//! The display's own receiver goes from the scale of one phase to that of the next at once.
//! The external navigator sets its own: it narrows evenly toward the airport and the final
//! approach fix, and down the final course as the beam of a localizer does.

use serde::{Deserialize, Serialize};

use crate::earth::{LatLon, wrap_180};
use crate::legs::{Code, Path, Segment};
use crate::navdata::{ApproachGuidance, FixRole, NavPoint, PointKind, ProcedureKind};
use crate::sensed::GpsFix;

use super::guidance::Habits;
use super::{CdiScale, CourseWidth, FlightPhase, LegKind, Navigation, PlanLeg, PointOrigin};

/// Within this distance of an airport the terminal scale applies.
const TERMINAL_NM: f64 = 30.0;
/// Farther than this from any airport the navigator is over an ocean: 190-02046-01, "GPS CDI Settings".
const OCEANIC_NM: f64 = 200.0;
/// The navigator goes over from one scale to the next in this distance.
const EASING_NM: f64 = 1.0;
/// Within this distance of the final approach fix the approach scale applies.
const APPROACH_NM: f64 = 2.0;
/// Track and bearing are within this of the final course where the navigator narrows its
/// scale toward the final approach fix.
pub(super) const TOWARD_FINAL_DEG: f64 = 45.0;
/// Full scale down a final course that has no width of its own.
const FINAL: CourseWidth = CourseWidth {
    at_end_ft: 350.0,
    opens_deg: 2.0,
};
/// Nearer to a fix than this its bearing says nothing of the way flown past it.
const BESIDE_NM: f64 = 0.3;
/// A leg off the course of the runway by less than this is still along it.
const ALIGNED_DEG: f64 = 3.0;

/// The widest full scale the crew lets the external navigator use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WidestScale {
    /// That of the phase of flight.
    #[default]
    Auto,
    /// Two nautical miles, as between terminal areas.
    Enroute,
    /// One nautical mile, as in a terminal area.
    Terminal,
    /// Three tenths of a nautical mile, as on an approach.
    Approach,
}

impl WidestScale {
    /// It, nautical miles.
    #[must_use]
    pub const fn nm(self) -> f64 {
        match self {
            Self::Auto | Self::Enroute => 2.0,
            Self::Terminal => 1.0,
            Self::Approach => 0.3,
        }
    }
}

/// How a receiver finds the full scale of the needle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Scaling {
    /// One scale for each phase of flight, of which the pilot may hold one.
    Steps(CdiScale),
    /// One that narrows and widens evenly, and is never wider than the crew wants.
    Even(WidestScale),
}

impl Scaling {
    /// The phase whose scale is held while `phase` is flown.
    pub(super) const fn step(self, phase: FlightPhase) -> FlightPhase {
        match self {
            Self::Steps(CdiScale::Fixed(held)) => held,
            Self::Steps(CdiScale::Auto) | Self::Even(_) => phase,
        }
    }
}

/// The two parts of a flight that keep to the course of a runway at first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Climb {
    Departure,
    Missed,
}

impl Climb {
    fn has(self, leg: &PlanLeg) -> bool {
        match self {
            Self::Departure => is_of(leg, ProcedureKind::Departure),
            Self::Missed => leg.role().is_missed(),
        }
    }
}

fn is_of(leg: &PlanLeg, kind: ProcedureKind) -> bool {
    leg.origin == PointOrigin::Procedure(kind)
}

fn airport(point: &NavPoint) -> Option<LatLon> {
    (point.kind == PointKind::Airport).then_some(point.at)
}

impl Navigation {
    /// The phase of flight at `fix`.
    pub(super) fn phase(&self, fix: &GpsFix, habits: Habits) -> FlightPhase {
        let scaling = habits.scaling;
        let Some(leg) = &self.leg else {
            return FlightPhase::Enroute;
        };
        let near_final = self.on_final()
            && leg.to.ends_at().is_some_and(|point| {
                fix.at.distance_nm(point.at) < APPROACH_NM
                    && (matches!(scaling, Scaling::Steps(_)) || self.leads_in(fix, point.at))
            });
        let is_terminal = match scaling {
            _ if self.service.has_terminal_scale() => true,
            _ if near_final || self.past_final_fix() => return FlightPhase::Approach,
            Scaling::Steps(_) => self.is_near_an_airport(fix.at),
            Scaling::Even(_) => self.is_in_terminal_area(fix.at),
        };
        let is_far = |airport: LatLon| fix.at.distance_nm(airport) > OCEANIC_NM;
        if is_terminal {
            FlightPhase::Terminal
        } else if habits.airport.is_some_and(is_far) {
            FlightPhase::Oceanic
        } else {
            FlightPhase::Enroute
        }
    }

    /// Full-scale deviation at `here` in a `phase`, nautical miles.
    pub(super) fn full_scale_nm(&self, here: LatLon, scaling: Scaling, phase: FlightPhase) -> f64 {
        let Scaling::Even(widest) = scaling else {
            return scaling.step(phase).full_scale_nm();
        };
        let automatic = match phase {
            _ if self.service.has_terminal_scale() => WidestScale::Terminal.nm(),
            FlightPhase::Approach => self.final_scale_nm(here),
            _ if self.is_departing() || self.is_going_around() => WidestScale::Approach.nm(),
            _ => self.terminal_scale_nm(here),
        };
        automatic.min(widest.nm())
    }

    /// The external navigator scales for a departure: it is still along the runway.
    #[must_use]
    pub fn is_departing(&self) -> bool {
        let departure = self.plan.procedure(ProcedureKind::Departure);
        let runway_deg = departure.and_then(|loaded| loaded.runway_deg);
        runway_deg.is_some_and(|deg| self.is_along(deg, Climb::Departure))
    }

    /// The external navigator scales for a missed approach: it is still along the final
    /// course.
    #[must_use]
    pub fn is_going_around(&self) -> bool {
        let path = self.final_path;
        path.is_some_and(|path| self.is_along(path.course_deg, Climb::Missed))
    }

    /// The leg flown is of the `climb` and goes on along the runway's course `deg`, as all
    /// before it did.
    fn is_along(&self, deg: f64, climb: Climb) -> bool {
        let Some(index) = self.index_in_order() else {
            return false;
        };
        let is_aligned = |course: f64| wrap_180(course - deg).abs() <= ALIGNED_DEG;
        let climbs_out = |leg: &PlanLeg| match (leg.leg().code(), leg.leg().path()) {
            // Where a procedure begins nothing has been flown.
            (Code::If, _) => true,
            (Code::Ca | Code::Fa, Path::Course { deg, .. }) => is_aligned(*deg),
            _ => false,
        };
        let mut before = self.plan.legs.iter().take(index);
        let active = self.plan.legs.get(index).filter(|leg| climb.has(leg));
        active
            .and_then(|leg| self.straight_deg(leg))
            .is_some_and(is_aligned)
            && before.all(|leg| !climb.has(leg) || climbs_out(leg))
    }

    /// The course of the active `leg`, if it is a straight one, without the turns at its ends.
    fn straight_deg(&self, leg: &PlanLeg) -> Option<f64> {
        match leg.leg().path() {
            Path::Course { deg, .. } => Some(*deg),
            Path::Start | Path::Track | Path::Direct => {
                let mut pieces = self.flown.as_ref()?.row().segments.iter();
                let line = pieces.rfind(|piece| matches!(piece, Segment::Line { .. }))?;
                Some(line.end_course_deg())
            }
            _ => None,
        }
    }

    fn is_near_an_airport(&self, here: LatLon) -> bool {
        let Some(leg) = &self.leg else {
            return false;
        };
        let runway = self.final_path.map(|path| path.end);
        let points = self.plan.points().chain(leg.to.point());
        leg.to.role() != FixRole::Enroute
            || points
                .chain(self.plan.destination())
                .filter_map(airport)
                .chain(runway)
                .any(|at| here.distance_nm(at) <= TERMINAL_NM)
    }

    fn is_in_terminal_area(&self, here: LatLon) -> bool {
        let within = |place: Option<LatLon>, nm: f64| {
            place.is_some_and(|place| here.distance_nm(place) <= nm)
        };
        within(self.goal(), TERMINAL_NM + EASING_NM)
            || within(self.origin(), TERMINAL_NM)
            || self.is_on_departure()
            || self.arrival_begun().is_some()
    }

    /// Full scale between the airports, nautical miles.
    fn terminal_scale_nm(&self, here: LatLon) -> f64 {
        let (enroute, terminal) = (WidestScale::Enroute.nm(), WidestScale::Terminal.nm());
        if self.is_on_departure() {
            return terminal;
        }
        let eased = |beyond_nm: f64| {
            let part = (beyond_nm / EASING_NM).clamp(0.0, 1.0);
            terminal + (enroute - terminal) * part
        };
        let about_airport = |at: LatLon| eased(here.distance_nm(at) - TERMINAL_NM);
        let widths = [
            self.goal().map(about_airport),
            self.origin().map(about_airport),
            self.departure_ended().map(|at| eased(here.distance_nm(at))),
            self.arrival_begun()
                .map(|at| eased(EASING_NM - here.distance_nm(at))),
        ];
        widths.into_iter().flatten().fold(enroute, f64::min)
    }

    /// The airport the flight leaves.
    fn origin(&self) -> Option<LatLon> {
        self.plan.points().next().and_then(airport)
    }

    /// The airport the flight goes to.
    fn goal(&self) -> Option<LatLon> {
        let leg = self.leg.as_ref()?;
        if leg.kind == LegKind::DirectTo {
            return leg.to.point().and_then(airport);
        }
        let runway = self.final_path.map(|path| path.end);
        // A plan with no airport but the one it leaves goes to none.
        let mut behind = self.plan.points().skip(1);
        let has_one = self.approach().is_some() || behind.any(|point| airport(point).is_some());
        let destination = self.plan.destination().filter(|_| has_one);
        destination.map(|point| point.at).or(runway)
    }

    /// Index in the plan of the active leg, where that is flown behind the one before it.
    fn index_in_order(&self) -> Option<usize> {
        match self.leg.as_ref()?.kind {
            LegKind::Plan(index) => Some(index),
            LegKind::DirectToPlan(_) | LegKind::DirectTo | LegKind::Vectors(_) => None,
        }
    }

    fn is_on_departure(&self) -> bool {
        let index = self.index_in_order();
        let leg = index.and_then(|index| self.plan.legs.get(index));
        leg.is_some_and(|leg| is_of(leg, ProcedureKind::Departure))
    }

    /// The end of the departure, once a leg of the plan behind it is flown.
    fn departure_ended(&self) -> Option<LatLon> {
        let flown = self.plan.legs.get(..self.index_in_order()?)?;
        let of_departure = |leg: &&PlanLeg| is_of(leg, ProcedureKind::Departure);
        flown.iter().rfind(of_departure)?.known_end()
    }

    /// The first point of the arrival or the approach being flown, once it is behind.
    fn arrival_begun(&self) -> Option<LatLon> {
        let index = self.index_in_order()?;
        let origin = &self.plan.legs.get(index)?.origin;
        let leads_down = [ProcedureKind::Arrival, ProcedureKind::Approach]
            .map(PointOrigin::Procedure)
            .contains(origin);
        let flown = self.plan.legs.get(..index).filter(|_| leads_down)?;
        let first = flown.iter().find(|leg| leg.origin == *origin)?;
        first.known_end()
    }

    /// The aircraft at `fix` comes to the final approach fix `to` along the final course.
    fn leads_in(&self, fix: &GpsFix, to: LatLon) -> bool {
        let Some(path) = self.final_path else {
            return true;
        };
        let is_toward = |deg: f64| wrap_180(deg - path.course_deg).abs() <= TOWARD_FINAL_DEG;
        let is_beside = fix.at.distance_nm(to) < BESIDE_NM;
        is_toward(fix.track_deg) && (is_beside || is_toward(fix.at.course_deg(to)))
    }

    /// Full scale on the final course and on the last miles before it, nautical miles.
    fn final_scale_nm(&self, here: LatLon) -> f64 {
        let widest = WidestScale::Approach.nm();
        let Some(path) = self.final_path else {
            return widest;
        };
        // "As defined for the approach" says the navigator's guide of an LPV approach only.
        let is_approved = self.has_approved_path();
        let width = path.width.filter(|_| is_approved).unwrap_or(FINAL);
        let angular = |at: LatLon| {
            let nm = width.full_scale_nm(path.out_nm(at).max(0.0));
            if is_approved { nm } else { nm.min(widest) }
        };
        let before = (!self.past_final_fix()).then(|| self.leg.as_ref()?.to.place());
        let Some(fix) = before.flatten() else {
            return angular(here);
        };
        let at_fix = angular(fix);
        let part = (here.distance_nm(fix) / APPROACH_NM).min(1.0);
        at_fix + (WidestScale::Terminal.nm() - at_fix) * part
    }

    /// The approach is flown with approved vertical guidance.
    fn has_approved_path(&self) -> bool {
        use ApproachGuidance::{LnavVnav, Lpv};
        let guidance = self.approach().map(|loaded| loaded.guidance);
        matches!(guidance, Some(Lpv | LnavVnav)) && self.is_as_published()
    }

    /// What the external navigator calls the phase of flight on its own screen.
    #[must_use]
    pub fn unit_phase_name(&self) -> &'static str {
        let phase = self.guidance.map(|guidance| guidance.phase);
        if phase == Some(FlightPhase::Approach) || self.service.has_terminal_scale() {
            self.phase_name()
        } else if self.is_departing() {
            "DPRT"
        } else if self.is_going_around() {
            "MAPR"
        } else {
            self.phase_name()
        }
    }
}
