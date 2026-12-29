//! A stretch that the crew plans: from one place to another, a leg of the plan, or all of it
//! (sec. 14.4 and 14.5).

use sim3x_lines::{Direction, Height, Miles, Seconds};

use crate::day::Day;

use crate::navigator::Navigator;

use super::{PlanPoint, PointName, Waypoint};

/// Where a stretch begins or ends that is not of the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StretchEnd {
    /// Where the leg that is flown does. The crew has chosen nothing else (sec. 14.4).
    Leg,
    /// Where the aircraft is.
    Aircraft,
    /// At a waypoint.
    Waypoint(Waypoint),
}

/// A part of a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlanPart {
    /// All of it, which is what the crew sees until it chooses a leg (190-02327-03 Rev. H,
    /// "Fuel Planning").
    #[default]
    Whole,
    /// The leg to a point.
    Leg(PlanPoint),
}

/// A stretch of which the unit wants to know how long it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stretch {
    /// From one place to another, straight over the ground.
    Between([StretchEnd; 2]),
    /// A part of a plan: of the one with this number in the catalogue, or of the one that is
    /// flown.
    Plan(Option<u32>, PlanPart),
}

/// What is known of one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchFacts {
    /// Which it is. Facts of another than the unit wants are not shown.
    pub stretch: Stretch,
    /// The part of the plan that it is now. A leg that was chosen can stand at another place
    /// since, and all of the plan takes the place of one that has left it.
    pub part: Option<PlanPart>,
    /// What the points are called at which it begins and ends.
    pub names: [PointName; 2],
    /// The waypoints there.
    pub waypoints: [Option<Waypoint>; 2],
    /// How long it is. The leg that is flown begins at the aircraft, and so does the whole plan
    /// with it. One that nobody flies counts from its first point. None for a leg that was flown
    /// already.
    pub distance: Option<Miles>,
    /// How far it is to its end over all legs before it.
    pub total: Option<Miles>,
    /// The true course of a single leg, or from one place to the other.
    pub track: Option<Direction>,
    /// The height that clears the ground along it. It is wanted while the crew
    /// [plans a trip](Navigator::plans_trip).
    pub safe: Option<Height>,
    /// The sun where it ends, on [that day](Navigator::trip_day).
    pub sun: Option<SunTimes>,
    /// The parts of the plan before it and behind it. All of the plan stands before its first
    /// leg (fig. 14-25 and 14-26).
    pub beside: [Option<PlanPart>; 2],
}

/// When the sun rises and sets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunTimes {
    /// On which day.
    pub day: Day,
    /// Seconds since the beginning of 1970.
    pub rises: Seconds,
    /// The same.
    pub sets: Seconds,
}

impl Navigator {
    /// What is known of the stretch that the crew plans.
    pub(crate) fn stretch_facts(&self) -> Option<&StretchFacts> {
        let stretch = self.stretch()?;
        let facts = self.plan()?.stretch.as_ref()?;
        // The unit's own position is the one that counts, and it may have none.
        let is_placed = match stretch {
            Stretch::Between([from, _]) => {
                from != StretchEnd::Aircraft || self.position().is_some()
            }
            Stretch::Plan(..) => true,
        };
        (facts.stretch == stretch && is_placed).then_some(facts)
    }
}
