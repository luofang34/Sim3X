//! What the unit gives to the instruments.

use sim3x_lines::Direction;

use crate::navigator::Navigator;
use crate::pages::{Page, StartPage};

/// Which way a station or waypoint lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToFrom {
    /// Ahead.
    To,
    /// Behind.
    From,
}

/// The guidance for the course indicator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CourseOutput {
    /// Where the needle for the course stands, as a share of full scale to the right.
    pub lateral: Option<f64>,
    /// Where the needle for the height stands, as a share of full scale upwards.
    pub vertical: Option<f64>,
    /// The flag for the direction.
    pub to_from: Option<ToFrom>,
    /// The annunciators are lit.
    pub annunciators: bool,
    /// The desired track.
    pub desired_track: Option<Direction>,
}

/// The desired track of the test, degrees.
const TEST_TRACK: f64 = 150.0;

impl Navigator {
    /// What the course indicator gets. A needle that is missing has its flag in view.
    ///
    /// The guidance along the plan comes from whoever flies by it, so there is something only while
    /// the page of the self-test is shown: its fixed test values (NPW-017, NPW-020). That they pause
    /// while a keypad stands over that page is assumed.
    pub fn course_output(&self) -> Option<CourseOutput> {
        let is_test = self.is_on() && self.session.pages.shown == Page::Start(StartPage::SelfTest);
        is_test.then(|| CourseOutput {
            lateral: Some(-0.5),
            vertical: Some(0.5),
            to_from: Some(ToFrom::To),
            annunciators: true,
            desired_track: Direction::new(TEST_TRACK).ok(),
        })
    }
}
