//! The stretch for which the crew plans at the navigator (190-01004-03 Rev. P, sec. 14.4 and
//! 14.5): between two places, or along the plan that is flown or one of the unit's catalogue.

use alloc::vec::Vec;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::suite::fms::{FlightPlan, ListedLeg, Navigation, PlanLeg};
use sim3x_avionics::sun;
use sim3x_lines::{Direction, Miles, Seconds};
use sim3x_navigator::{
    Day, PlanPart, PlanPoint, Stretch, StretchEnd, StretchFacts, SunTimes, Text, Waypoint,
};

use super::{goal, ident_at, place_again};
use crate::Stack;
use crate::stations::{cut, waypoint};

const DAY_S: f64 = 86_400.0;

/// The plan along which a stretch leads.
#[derive(Clone, Copy)]
enum Route<'a> {
    /// The one that is flown.
    Flown(&'a Navigation),
    /// One of the catalogue, which counts from its first point.
    Stored(&'a FlightPlan),
}

impl<'a> Route<'a> {
    const fn plan(self) -> &'a FlightPlan {
        match self {
            Self::Flown(flown) => &flown.plan,
            Self::Stored(plan) => plan,
        }
    }

    /// The place of the leg that is flown.
    fn active(self) -> Option<usize> {
        match self {
            Self::Flown(flown) => flown.active_index(),
            Self::Stored(_) => None,
        }
    }

    fn figures(self, suite: &Suite) -> Vec<ListedLeg> {
        match self {
            Self::Flown(flown) => flown.listed(&suite.unflown_legs(flown)),
            Self::Stored(plan) => plan.listed(),
        }
    }

    /// The place at which the plan ends: behind the missed approach point lies only what is flown
    /// when the aircraft does not land.
    fn end(self) -> Option<usize> {
        let legs = self.plan().legs.iter().enumerate();
        let mut ahead = legs.skip(self.active().unwrap_or_default());
        let is_missed = |(_, leg): &(usize, &PlanLeg)| leg.role() == FixRole::MissedApproachPoint;
        let has_goal = |(_, leg): &(usize, &PlanLeg)| goal(leg).is_some();
        let last = ahead.clone().rfind(has_goal);
        ahead.find(is_missed).or(last).map(|(place, _)| place)
    }

    /// The places over which `part` of it leads. The aircraft is `here`.
    fn way(self, part: Option<PlanPart>, here: Option<LatLon>) -> Vec<LatLon> {
        let active = self.active();
        let (first, last) = match part {
            Some(PlanPart::Leg(point)) => (point.place, Some(point.place)),
            // The point at the first place is where the plan begins.
            Some(PlanPart::Whole) | None => (active.unwrap_or(1), self.end()),
        };
        let legs = &self.plan().legs;
        let from = if active == Some(first) {
            here
        } else {
            legs.iter().take(first).rev().find_map(PlanLeg::place)
        };
        let behind = last.map_or(0, |last| last.saturating_add(1));
        let ends = legs.iter().take(behind).skip(first);
        from.into_iter()
            .chain(ends.filter_map(PlanLeg::place))
            .collect()
    }
}

impl Stack {
    /// What is known of the stretch that the crew plans at the navigator, while `suite` flies.
    /// Nothing is once the plan has left the catalogue along which it leads.
    pub(super) fn stretch(&self, suite: &Suite) -> Option<StretchFacts> {
        let unit = self.navigator()?;
        let stretch = unit.stretch()?;
        let known = match stretch {
            Stretch::Between(ends) => straight(stretch, ends, suite),
            Stretch::Plan(stored, part) => along(stretch, part, self.route(stored, suite)?, suite),
        };
        let end = self.way(&known, suite).last().copied();
        let sun = end.zip(unit.trip_day());
        Some(StretchFacts {
            sun: sun.and_then(|(end, day)| sun_at(end, day)),
            ..known
        })
    }

    /// The places over which the stretch leads of which this is `known`, to the one where it ends.
    pub(crate) fn way(&self, known: &StretchFacts, suite: &Suite) -> Vec<LatLon> {
        let here = place_of_aircraft(suite);
        match known.stretch {
            Stretch::Between([begins, _]) => {
                let [from, to] = known.waypoints.map(|end| end.map(place_of));
                let from = match begins {
                    StretchEnd::Aircraft => here,
                    StretchEnd::Leg | StretchEnd::Waypoint(_) => from,
                };
                to.map_or_else(Vec::new, |to| from.into_iter().chain([to]).collect())
            }
            Stretch::Plan(stored, _) => {
                let route = self.route(stored, suite);
                route.map_or_else(Vec::new, |route| route.way(known.part, here))
            }
        }
    }

    /// The plan of the catalogue with the number `stored`, or the one that `suite` flies.
    fn route<'a>(&'a self, stored: Option<u32>, suite: &'a Suite) -> Option<Route<'a>> {
        match stored {
            Some(number) => self.stored_plan(number).map(Route::Stored),
            None => Some(Route::Flown(&suite.fms.navigator.flown)),
        }
    }
}

fn place_of_aircraft(suite: &Suite) -> Option<LatLon> {
    suite.sensed.navigator.fix.as_ref().map(|fix| fix.at)
}

/// When the sun rises and sets at `place` on `day`, which is that of the place.
fn sun_at(place: LatLon, day: Day) -> Option<SunTimes> {
    // While it is noon at Greenwich all places have the same day.
    let noon_s = (f64::from(day.since_1970()) + 0.5) * DAY_S;
    let [rises, sets] = sun::rise_and_set(place, noon_s)?.map(|utc_s| Seconds::new(utc_s).ok());
    Some(SunTimes {
        day,
        rises: rises?,
        sets: sets?,
    })
}

/// What is known of the `stretch` between these `ends`.
fn straight(stretch: Stretch, ends: [StretchEnd; 2], suite: &Suite) -> StretchFacts {
    let waypoints = between(ends, &suite.fms.navigator.flown);
    let [from, to] = waypoints.map(|end| end.map(place_of));
    let from = match ends {
        [StretchEnd::Aircraft, _] => place_of_aircraft(suite),
        _ => from,
    };
    let places = from.zip(to);
    let distance = places.and_then(|(from, to)| Miles::new(from.distance_nm(to)).ok());
    StretchFacts {
        stretch,
        part: None,
        names: waypoints.map(|end| end.map_or(Text::EMPTY, |waypoint| waypoint.ident)),
        waypoints,
        distance,
        total: distance,
        track: places.and_then(|(from, to)| Direction::new(from.course_deg(to)).ok()),
        safe: None,
        sun: None,
        beside: [None; 2],
    }
}

fn place_of(waypoint: Waypoint) -> LatLon {
    LatLon::new(waypoint.latitude.get(), waypoint.longitude.get())
}

/// The waypoints at the `ends`. Where the crew has chosen none, those of the leg that is flown
/// stand there (sec. 14.4).
fn between(ends: [StretchEnd; 2], flown: &Navigation) -> [Option<Waypoint>; 2] {
    let legs = &flown.plan.legs;
    let point = |leg: &PlanLeg| leg.ends_at().and_then(waypoint);
    let of_leg = match flown.active_index() {
        Some(place) => {
            let mut before = legs.iter().take(place).rev();
            [before.find_map(point), legs.get(place).and_then(point)]
        }
        // A direct course outside the plan.
        None => [None, flown.leg.as_ref().and_then(|leg| point(&leg.to))],
    };
    let [from, to] = ends;
    let [first, last] = of_leg;
    [(from, first), (to, last)].map(|(end, of_leg)| match end {
        StretchEnd::Leg => of_leg,
        StretchEnd::Aircraft => None,
        StretchEnd::Waypoint(waypoint) => Some(waypoint),
    })
}

/// What is known of `part` of the plan. One that is not flown counts from its start.
fn along(stretch: Stretch, part: PlanPart, route: Route<'_>, suite: &Suite) -> StretchFacts {
    let plan = route.plan();
    let figures = route.figures(suite);
    // The point at the first place is where the plan begins.
    let places = 1..plan.legs.len();
    let leg = |place: usize| {
        let ident = ident_at(plan, place, suite)?;
        Some(PlanPart::Leg(PlanPoint { place, ident }))
    };
    let miles = |nm: Option<f64>| Miles::new(nm?).ok();
    let chosen = match part {
        PlanPart::Whole => None,
        PlanPart::Leg(chosen) => place_again(chosen, places.clone(), plan, suite),
    };
    let Some(place) = chosen else {
        let total = route.end().and_then(|place| figures.get(place));
        let total = miles(total.and_then(|figures| figures.total_nm));
        return StretchFacts {
            stretch,
            part: Some(PlanPart::Whole),
            names: plan
                .ends()
                .map(|end| end.map_or(Text::EMPTY, |point| cut(&point.ident))),
            waypoints: [None; 2],
            distance: total,
            total,
            track: None,
            safe: None,
            sun: None,
            beside: [None, places.clone().next().and_then(leg)],
        };
    };
    let figures = figures.get(place).copied().unwrap_or_default();
    let before = place.saturating_sub(1);
    let name = |place| ident_at(plan, place, suite).unwrap_or(Text::EMPTY);
    StretchFacts {
        stretch,
        part: leg(place),
        names: [name(before), name(place)],
        waypoints: [None; 2],
        distance: miles(figures.nm),
        total: miles(figures.total_nm),
        track: figures.course_deg.and_then(|deg| Direction::new(deg).ok()),
        safe: None,
        sun: None,
        beside: [
            if before == 0 {
                Some(PlanPart::Whole)
            } else {
                leg(before)
            },
            place.checked_add(1).and_then(leg),
        ],
    }
}
