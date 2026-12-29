//! The heading or the course of a leg that leads to no waypoint, as it is written.

use crate::navigator::Navigator;
use crate::plan::{CourseBy, LegCourse};

use super::angle::Angle;

/// What is flown on such a leg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CourseView {
    /// A heading or a course.
    pub by: CourseBy,
    /// Its direction. None stands for dashes.
    pub angle: Option<Angle>,
}

impl Navigator {
    pub(super) fn course_view(&self, course: LegCourse) -> CourseView {
        CourseView {
            by: course.by,
            angle: self.angle(course.direction),
        }
    }
}
