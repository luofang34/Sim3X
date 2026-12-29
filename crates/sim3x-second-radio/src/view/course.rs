//! The needle of the course on the screen.

use super::{Ink, Lit, Look};
use crate::course::{Course, SCALE_DEG};
use crate::navigation::is_range;
use crate::place::Focus;
use crate::radio::SecondRadio;

/// The needle: a scale with a bar for the course in its middle, two circles at each side for 5
/// and 10 degrees, and a pointer for the aircraft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CourseView {
    /// What is received on the channel.
    pub kind: Lit<&'static str>,
    /// The pointer. Without a signal that can be used there is none, and no scale either
    /// (190-02766-02, "CDI").
    pub pointer: Option<Pointer>,
    /// The selected course.
    pub course: Lit<Course>,
    /// The window of the course.
    pub look: Look,
}

/// The pointer of the needle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    /// It points up: the course leads to the station. Otherwise it leads away from it.
    pub is_to: bool,
    /// How far right of the bar it stands, degrees of the scale. It goes no further than
    /// [`SCALE_DEG`] to either side.
    pub right: f64,
    /// The aircraft is further away than that.
    pub beyond: Option<Beyond>,
}

/// What stands beside a pointer at the end of its scale, with an arrow to that side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Beyond {
    /// How far the aircraft is from the course, whole degrees. With a localizer nobody knows.
    pub degrees: Option<u16>,
}

impl SecondRadio {
    pub(super) fn course_view(&self) -> CourseView {
        let has_knob = self.has_knob(Focus::Function);
        let pointer = self.pointer();
        CourseView {
            // That a localizer is called so, with a glide slope or without, is assumed, and that
            // the name turns grey while nothing is received.
            kind: Lit {
                value: if is_range(self.memory.nav.channels.active) {
                    "VOR"
                } else {
                    "LOC"
                },
                ink: if pointer.is_some() {
                    Ink::Green
                } else {
                    Ink::Grey
                },
            },
            pointer,
            course: Lit {
                value: self.memory.course,
                ink: if has_knob { Ink::Cyan } else { Ink::White },
            },
            look: if has_knob { Look::Framed } else { Look::Plain },
        }
    }

    fn pointer(&self) -> Option<Pointer> {
        let deviation = self.deviation()?;
        let away = deviation.right.abs();
        Some(Pointer {
            is_to: deviation.is_to,
            right: deviation.right.clamp(-SCALE_DEG, SCALE_DEG),
            beyond: (away > SCALE_DEG).then(|| Beyond {
                degrees: deviation.is_measured.then_some((away + 0.5) as u16),
            }),
        })
    }
}
