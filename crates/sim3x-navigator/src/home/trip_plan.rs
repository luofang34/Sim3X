//! The page on which the crew plans a trip (190-01004-03 Rev. P, sec. 14.4).
//!
//! The section tells what it works out. Until the crew chooses a time it departs now
//! (190-02046-01 Rev. A, sec. 5.9, "Departure time"). Assumed, as of the page for the fuel: what
//! was chosen does not outlast the power, and a page that nobody has touched takes the ground
//! speed that was entered and not the measured one.

use sim3x_lines::{Direction, Height, Miles, Refused, Seconds};

use crate::day::Day;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::plan::Stretch;

use super::stretch::Planner;
use super::{StretchPlan, TimeOf, UtilityPage};

const HOUR_S: f64 = 3_600.0;
/// How many figures the ground speed has at most, before the point and after it (fig. 14-20).
const SPEED_FIGURES: [u32; 2] = [3, 0];

/// A touch of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TripPlanTouch {
    /// 'Use Sensor Data'.
    Sensors,
    /// 'Ground Speed'.
    GroundSpeed,
}

/// The page, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum TripPlanPage {
    /// The one with all that is set.
    Shown,
    /// The keypad for the ground speed.
    GroundSpeed(NumberEntry),
    /// What is worked out.
    Results,
}

/// What the crew has set there.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct TripPlan {
    pub(crate) uses_sensors: bool,
    ground_kt: Option<f64>,
    /// None as long as the time is the present one.
    pub(super) departs: Option<Seconds>,
    pub(crate) stretch: StretchPlan,
}

/// What the page works out. None stands for dashes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct TripResults {
    pub(crate) distance: Option<Miles>,
    /// The true one of a single leg.
    pub(crate) track: Option<Direction>,
    pub(crate) safe: Option<Height>,
    pub(crate) enroute_s: Option<f64>,
    pub(crate) arrives: Option<Seconds>,
    /// When the sun rises and sets where the stretch ends.
    pub(crate) sun: [Option<Seconds>; 2],
}

impl Navigator {
    pub(super) fn touch_trip_plan(&mut self, touch: TripPlanTouch) -> Result<(), Refused> {
        let plan = &mut self.session.trip_plan;
        match touch {
            TripPlanTouch::Sensors => plan.uses_sensors = !plan.uses_sensors,
            TripPlanTouch::GroundSpeed if !plan.uses_sensors => {
                let entry = NumberEntry::limited(self.trip_speed(), SPEED_FIGURES);
                self.open_utility(UtilityPage::TripPlan(TripPlanPage::GroundSpeed(entry)));
            }
            TripPlanTouch::GroundSpeed => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    fn trip_kt(&self) -> Option<f64> {
        let plan = &self.session.trip_plan;
        if plan.uses_sensors {
            Some(self.position()?.ground_speed?.get())
        } else {
            plan.ground_kt
        }
    }

    /// The ground speed in the unit of the crew.
    pub(crate) fn trip_speed(&self) -> Option<f64> {
        Some(self.trip_kt()? * self.memory.settings.units.distance.of_a_mile())
    }

    /// 'Enter' on the keypad for it.
    pub(super) fn enter_trip_speed(&mut self, entry: &NumberEntry) -> Result<(), Refused> {
        let value = entry.value().ok_or(Refused::KeyInhibited)?;
        let of_a_mile = self.memory.settings.units.distance.of_a_mile();
        self.session.trip_plan.ground_kt = Some(value / of_a_mile);
        self.session.pages.back();
        Ok(())
    }

    /// The crew plans a trip, for which the unit wants to know the height that clears the ground
    /// along the stretch.
    pub fn plans_trip(&self) -> bool {
        self.planner() == Some(Planner::Trip)
    }

    /// The day on which the trip begins, by the clock of the crew. The unit wants to know the sun
    /// of that day where the trip ends.
    pub fn trip_day(&self) -> Option<Day> {
        let departs = self.chosen_time(TimeOf::Departure);
        let departs = departs.filter(|_| self.plans_trip())?;
        Some(self.written_as_time(departs).day)
    }

    pub(crate) fn trip_results(&self) -> TripResults {
        let Some(facts) = self.stretch_facts() else {
            return TripResults::default();
        };
        let ground_kt = self.trip_kt().filter(|kt| *kt > 0.0);
        let lasts_s = |way: Option<Miles>| Some(way?.get() / ground_kt? * HOUR_S);
        // Along the plan that is flown the aircraft is under way already, and has the legs before
        // the chosen one still to fly. Along another it has all of them before it when it departs.
        let departs = self.chosen_time(TimeOf::Departure);
        let (begins, until) = match facts.stretch {
            Stretch::Between(_) => (departs, facts.distance),
            Stretch::Plan(Some(_), _) => (departs, facts.total),
            Stretch::Plan(None, _) => (self.present(), facts.total),
        };
        let arrives = begins.zip(lasts_s(until));
        let arrives = arrives.map(|(begins, lasts_s)| begins.get() + lasts_s);
        let sun = facts.sun.filter(|sun| Some(sun.day) == self.trip_day());
        TripResults {
            distance: facts.distance,
            track: facts.track,
            safe: facts.safe,
            enroute_s: lasts_s(facts.distance),
            arrives: arrives.and_then(|utc_s| Seconds::new(utc_s).ok()),
            sun: [sun.map(|sun| sun.rises), sun.map(|sun| sun.sets)],
        }
    }
}
