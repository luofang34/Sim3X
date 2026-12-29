//! The page on which the crew plans a trip (sec. 14.4).

use sim3x_lines::{Height, Miles};

use super::{AirView, Angle, StretchView};
use crate::clock::ToTheMinute;
use crate::day::Day;
use crate::home::{TimeOf, TripPlanPage, UtilityKey};
use crate::navigator::Navigator;
use crate::number::NumberEntry;

/// The page, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TripPlanView {
    /// The one with all that is set.
    Shown(TripPlanShown),
    /// The keypad for the ground speed.
    GroundSpeed(NumberEntry),
    /// What is worked out.
    Results(TripPlanResults),
}

impl TripPlanView {
    /// The key for the ground speed, and the title of its keypad.
    pub const GROUND_SPEED: &str = "Ground Speed";

    /// What stands over both pages.
    pub const fn title() -> &'static str {
        UtilityKey::TripPlan.as_str()
    }
}

/// What the page begins with (fig. 14-15 and 14-22).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TripPlanShown {
    /// The stretch.
    pub stretch: Option<StretchView>,
    /// It takes the measured ground speed, whose place is no key then.
    pub uses_sensors: bool,
    /// When it begins.
    pub time: Option<ToTheMinute>,
    /// On which day.
    pub date: Option<Day>,
    /// The ground speed in the unit of the crew.
    pub ground_speed: Option<f64>,
}

impl TripPlanShown {
    /// The key that has it take the measured ground speed.
    pub const SENSORS: &str = AirView::SENSORS;
}

/// What is worked out (fig. 14-21, 14-25 and 14-26). None stands for dashes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TripPlanResults {
    /// The stretch.
    pub stretch: Option<StretchView>,
    /// How long it is.
    pub distance: Option<Miles>,
    /// The desired track of a single leg.
    pub track: Option<Angle>,
    /// The height that clears the ground along it.
    pub safe: Option<Height>,
    /// How long it takes, seconds.
    pub enroute_s: Option<f64>,
    /// When the aircraft arrives.
    pub arrives: Option<ToTheMinute>,
    /// When the sun rises and sets where it ends.
    pub sun: [Option<ToTheMinute>; 2],
}

impl TripPlanResults {
    /// The names of the values, but for the sun's.
    pub const NAMES: [&str; 5] = ["DIS", "DTK", "ESA", "ETE", "ETA"];
    /// That of the sun's times.
    pub const SUN: &str = "Sunrise / Sunset (Dest)";
}

impl Navigator {
    pub(super) fn trip_plan_view(&self, page: TripPlanPage) -> TripPlanView {
        let written = |utc| ToTheMinute(self.written_as_time(utc));
        match page {
            TripPlanPage::Shown => {
                let departs = self.chosen_time(TimeOf::Departure).map(written);
                TripPlanView::Shown(TripPlanShown {
                    stretch: self.stretch_view(),
                    uses_sensors: self.session.trip_plan.uses_sensors,
                    time: departs,
                    date: departs.map(|ToTheMinute(clock)| clock.day),
                    ground_speed: self.trip_speed(),
                })
            }
            TripPlanPage::GroundSpeed(entry) => TripPlanView::GroundSpeed(entry),
            TripPlanPage::Results => {
                let results = self.trip_results();
                TripPlanView::Results(TripPlanResults {
                    stretch: self.stretch_view(),
                    distance: results.distance,
                    track: results.track.and_then(|track| self.angle(track)),
                    safe: results.safe,
                    enroute_s: results.enroute_s,
                    arrives: results.arrives.map(written),
                    sun: results.sun.map(|at| at.map(written)),
                })
            }
        }
    }
}
