//! What is flown on a leg of the plan that leads to no waypoint (fig. 6-7).

use sim3x_lines::Direction;

use crate::choices::choices;

choices!(
    /// How the direction of such a leg is flown.
    CourseBy {
        /// It is a heading. The wind moves the aircraft over the ground.
        Heading => "HDG",
        /// It is a course over the ground.
        Course => "CRS",
    }
);

/// The heading or the course of a leg that leads to no waypoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegCourse {
    /// Which of them.
    pub by: CourseBy,
    /// The true direction.
    pub direction: Direction,
    /// The leg ends with the turn onto the next one. It is called by its course: there is
    /// nothing else to tell.
    pub is_all: bool,
}
