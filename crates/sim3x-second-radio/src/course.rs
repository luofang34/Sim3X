//! The selected course, and how the aircraft lies to it.

use serde::{Deserialize, Serialize};
use sim3x_lines::Guidance;

use crate::radio::SecondRadio;

/// The scale ends so many degrees from the course (190-02766-02, "CDI").
pub const SCALE_DEG: f64 = 11.0;
/// How far from its beam a localizer has the pointer at the end of the scale, degrees. The
/// guide has the scale only for ranges: that a localizer fills it as it does that of the
/// display is assumed.
const LOCALIZER_DEG: f64 = 2.5;
/// Degrees for a click of the outer knob; the inner one has one. Both are assumed.
const COARSE: i32 = 10;

/// A magnetic course in whole degrees from 1 to 360, which is north.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u16", into = "u16")]
pub struct Course(u16);

impl Course {
    /// North, where a unit begins that was never told another. That is assumed.
    pub const NORTH: Self = Self(360);

    /// The course of so many degrees, however many times round.
    pub const fn new(degrees: u16) -> Self {
        match degrees % 360 {
            0 => Self::NORTH,
            degrees => Self(degrees),
        }
    }

    /// Its degrees.
    pub const fn get(self) -> u16 {
        self.0
    }

    /// It so many degrees further round.
    fn turned(self, by: i32) -> Self {
        let sum = i32::from(self.0).wrapping_add(by.rem_euclid(360));
        Self::new(u16::try_from(sum).unwrap_or(self.0))
    }
}

impl Default for Course {
    fn default() -> Self {
        Self::NORTH
    }
}

impl From<u16> for Course {
    fn from(degrees: u16) -> Self {
        Self::new(degrees)
    }
}

impl From<Course> for u16 {
    fn from(course: Course) -> Self {
        course.0
    }
}

/// How the aircraft lies to the selected course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Deviation {
    /// The course leads to the station and not away from it.
    pub(crate) is_to: bool,
    /// How far the aircraft is to the right of the course, degrees of the scale.
    pub(crate) right: f64,
    /// These are degrees around the station, as with a range.
    pub(crate) is_measured: bool,
}

impl SecondRadio {
    /// The course that an indicator beside the unit has selected, while it tells that.
    const fn told_course(&self) -> Option<Course> {
        if self.setup.hears_course {
            self.inputs.course
        } else {
            None
        }
    }

    /// Takes the course that is told for its own. It keeps it when nobody tells one any more.
    pub(crate) const fn follow_course(&mut self) {
        if let Some(course) = self.told_course() {
            self.memory.course = course;
        }
    }

    /// Whether the crew can turn the course by the knobs of the unit: as long as nobody tells
    /// one (190-02766-02, "Specify an OBS Course" and "OBS Source Lost").
    pub(crate) const fn turns_course(&self) -> bool {
        self.told_course().is_none()
    }

    /// Whether an indicator that is there for it tells no course.
    pub(crate) const fn has_lost_course(&self) -> bool {
        self.setup.hears_course && self.turns_course()
    }

    /// The course goes by `clicks` of either part of the double knob.
    pub(crate) fn turn_course(&mut self, clicks: i32, is_outer: bool) {
        let step = if is_outer { COARSE } else { 1 };
        self.memory.course = self.memory.course.turned((clicks % 360) * step);
    }

    /// The course that leads straight to the range that is received.
    pub(crate) fn direct_course(&self) -> Option<Course> {
        self.shown_degrees(crate::memory::VorInfo::To)
            .map(Course::new)
    }

    /// How the aircraft lies to the course by what the receiver has now. The guide calls the
    /// pointer the aircraft and the bar in the middle the course, towards which one flies
    /// ("CDI"). Two pictures under "Specify an OBS Course" have the pointer on the other side
    /// for the numbers in them; the words are followed.
    pub(crate) fn deviation(&self) -> Option<Deviation> {
        match self.nav_signal()?.guidance {
            Guidance::Vor { radial } => {
                let course = f64::from(self.memory.course.get());
                let from = turn(radial.get() - course);
                let is_to = !(-90.0..=90.0).contains(&from);
                Some(Deviation {
                    is_to,
                    // Inbound the course is seen from its other end.
                    right: if is_to { -turn(from + 180.0) } else { from },
                    is_measured: true,
                })
            }
            // A localizer says nothing of a way to it or from it. That the pointer stands as
            // for a course to the station is assumed.
            Guidance::Localizer { right, .. } => Some(Deviation {
                is_to: true,
                right: -right.get() * SCALE_DEG / LOCALIZER_DEG,
                is_measured: false,
            }),
        }
    }
}

/// `degrees` as a turn from -180 to 180.
fn turn(degrees: f64) -> f64 {
    let within = degrees % 360.0;
    if within > 180.0 {
        within - 360.0
    } else if within < -180.0 {
        within + 360.0
    } else {
        within
    }
}
