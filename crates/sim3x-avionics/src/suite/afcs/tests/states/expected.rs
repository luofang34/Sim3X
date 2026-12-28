//! The transition table of the director and the autopilot: what every key and every step
//! make of every combination of modes, as the pilot's guide has it.
//!
//! The table goes by the facts of a world alone; it asks the director nothing.

use super::super::super::{Afcs, ArmedDescent, Disconnect, Lateral, Vertical};
use super::facts::Fact::*;
use super::facts::Facts;
use crate::refusal::DirectorRefusal;
use Lateral::{BackCourse, Gps, Roll, Vor};
use Vertical::{Glidepath, Glideslope, Pitch, Profile};
pub(super) use keys::pressed;
pub(super) use steps::{sourceless, stepped};

mod keys;
mod steps;

/// The localizer mode.
const LOC: Lateral = Lateral::Localizer;

/// How the autopilot's disconnection is alerted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Alert {
    None,
    ByHand,
    Failure,
}

/// The modes as the crew sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Modes {
    pub(super) director: bool,
    pub(super) engaged: bool,
    pub(super) alert: Alert,
    pub(super) lateral: Lateral,
    pub(super) lateral_armed: Option<Lateral>,
    pub(super) vertical: Vertical,
    pub(super) altitude_armed: Option<Vertical>,
    pub(super) descent_armed: Option<ArmedDescent>,
    pub(super) path_armed: Option<Vertical>,
    /// The director has armed the localizer the source changed itself to. It does so once;
    /// the crew may take it off again.
    pub(super) switch_answered: bool,
    /// The course that the approach key has chosen where the approach has no path, while it is
    /// flown or armed.
    pub(super) approach_course: Option<Lateral>,
}

impl Modes {
    pub(super) fn of(afcs: &Afcs) -> Self {
        Self {
            director: afcs.director,
            engaged: afcs.engaged,
            alert: match afcs.disconnect {
                None => Alert::None,
                Some(Disconnect::Manual(_)) => Alert::ByHand,
                Some(Disconnect::Automatic) => Alert::Failure,
            },
            lateral: afcs.lateral,
            lateral_armed: afcs.lateral_armed,
            vertical: afcs.vertical,
            altitude_armed: afcs.altitude_armed,
            descent_armed: afcs.descent_armed,
            path_armed: afcs.path_armed,
            switch_answered: afcs.switch_answered,
            approach_course: afcs.approach_course,
        }
    }

    /// The course the crew chose to fly, flown or armed.
    fn on(&self, course: Lateral) -> bool {
        self.lateral == course || self.lateral_armed == Some(course)
    }

    fn on_a_course(&self) -> bool {
        self.lateral_armed.is_some()
            || matches!(self.lateral, Gps | Vor | Lateral::Localizer | BackCourse)
    }

    /// The path of an approach is flown or armed.
    fn on_a_path(&self) -> bool {
        self.path_armed.is_some() || matches!(self.vertical, Glidepath | Glideslope)
    }

    /// Everything off (p. 303).
    fn turn_off(&mut self) {
        self.director = false;
        (self.lateral, self.vertical) = (Roll, Pitch);
        self.disarm();
    }

    fn disarm(&mut self) {
        (self.lateral_armed, self.path_armed, self.descent_armed) = (None, None, None);
    }

    fn leave_path(&mut self) {
        self.path_armed = None;
        if matches!(self.vertical, Glidepath | Glideslope) {
            self.vertical = Pitch;
        }
    }

    fn choose(&mut self, mode: Vertical) {
        // Another vertical mode chosen while a descent is flown arms it again (p. 312).
        if self.vertical == Profile {
            self.descent_armed = Some(ArmedDescent::Interrupted);
        }
        self.vertical = if self.vertical == mode { Pitch } else { mode };
    }

    /// What follows from the modes themselves: a path has its course, and a vertical mode
    /// that climbs or descends has an altitude to capture (pp. 306, 313, 316, 84).
    fn settled(mut self, facts: Facts) -> Self {
        self.approach_course = self.approach_course.filter(|course| self.on(*course));
        let course = |path| course_of(path, facts);
        if course(self.vertical).is_some_and(|course| self.lateral != course) {
            self.vertical = Pitch;
        }
        self.path_armed = self
            .path_armed
            .filter(|p| course(*p).is_none_or(|c| self.on(c)));
        let along = course(Profile).is_none_or(|c| self.lateral == c);
        self.descent_armed = self.descent_armed.filter(|_| along);
        self.altitude_armed = match self.vertical {
            _ if !self.director => None,
            Vertical::SelectedCapture | Vertical::ProfileCapture => Some(Vertical::Altitude),
            Vertical::Altitude | Vertical::Level | Glidepath | Glideslope => None,
            _ if !facts.has(Air) => None,
            mode if facts.has(TargetFirst) && (mode == Profile || self.descent_armed.is_some()) => {
                Some(Vertical::ProfileCapture)
            }
            _ => Some(Vertical::SelectedCapture),
        };
        self
    }
}

/// What there is no descent with (the autopilot's supplement, section 4, the note about
/// vertical navigation).
fn barred(facts: Facts) -> Option<DirectorRefusal> {
    if facts.has(Ground) {
        Some(DirectorRefusal::OnGround)
    } else if !facts.has(GpsSource) {
        Some(DirectorRefusal::SourceNotGps)
    } else if facts.has(CourseHeld) {
        Some(DirectorRefusal::CourseHeld)
    } else if facts.has(PastFinal) {
        Some(DirectorRefusal::PastFinalFix)
    } else {
        None
    }
}

/// The lateral mode a path is flown with (pp. 84, 315, 316).
fn course_of(path: Vertical, facts: Facts) -> Option<Lateral> {
    match path {
        Glideslope => Some(LOC),
        Glidepath => Some(Gps),
        Profile if !facts.has(FreeDescent) => Some(Gps),
        _ => None,
    }
}

/// The course that the source gives, once it can be followed (pp. 321, 328).
fn course_given(facts: Facts) -> Lateral {
    if facts.has(GpsSource) {
        Gps
    } else if facts.has(Range) {
        Vor
    } else if facts.has(Back) {
        BackCourse
    } else {
        LOC
    }
}
