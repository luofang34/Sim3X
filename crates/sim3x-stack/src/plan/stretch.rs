//! The stretch for which the crew plans at the navigator (190-01004-03 Rev. P, sec. 14.4 and
//! 14.5).

use alloc::vec::Vec;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::suite::fms::{Navigation, PlanLeg};
use sim3x_avionics::sun;
use sim3x_lines::{Direction, Miles, Seconds};
use sim3x_navigator::{
    Day, PlanPart, PlanPoint, Stretch, StretchEnd, StretchFacts, SunTimes, Text, Waypoint,
};

use super::{goal, ident_at, place_again};
use crate::stations::waypoint;

const DAY_S: f64 = 86_400.0;

/// What `suite` knows of `stretch`, with the sun of `day` where it ends.
pub(super) fn facts(stretch: Stretch, day: Option<Day>, suite: &Suite) -> StretchFacts {
    let known = without_sun(stretch, suite);
    let end = way(&known, suite).last().copied();
    StretchFacts {
        sun: end.zip(day).and_then(|(end, day)| sun_at(end, day)),
        ..known
    }
}

/// The places over which the stretch leads of which this is `known`, to the one where it ends.
pub(crate) fn way(known: &StretchFacts, suite: &Suite) -> Vec<LatLon> {
    let flown = &suite.fms.navigator.flown;
    let here = suite.sensed.navigator.fix.as_ref().map(|fix| fix.at);
    if let Stretch::Between([begins, _]) = known.stretch {
        let [from, to] = known.waypoints.map(|end| end.map(place_of));
        let from = match begins {
            StretchEnd::Aircraft => here,
            StretchEnd::Leg | StretchEnd::Waypoint(_) => from,
        };
        return to.map_or_else(Vec::new, |to| from.into_iter().chain([to]).collect());
    }
    let active = flown.active_index();
    let (first, last) = match known.part {
        Some(PlanPart::Leg(point)) => (point.place, Some(point.place)),
        // The point at the first place is where the plan begins.
        Some(PlanPart::Whole) | None => (active.unwrap_or(1), end(flown)),
    };
    let legs = &flown.plan.legs;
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

fn without_sun(stretch: Stretch, suite: &Suite) -> StretchFacts {
    let flown = &suite.fms.navigator.flown;
    match stretch {
        Stretch::Between(ends) => {
            let waypoints = between(ends, flown);
            let places = match ends {
                [StretchEnd::Aircraft, _] => {
                    let here = suite.sensed.navigator.fix.as_ref().map(|fix| fix.at);
                    [here, waypoints[1].map(place_of)]
                }
                _ => waypoints.map(|end| end.map(place_of)),
            };
            let distance = match places {
                [Some(from), Some(to)] => Miles::new(from.distance_nm(to)).ok(),
                _ => None,
            };
            StretchFacts {
                stretch,
                part: None,
                names: waypoints.map(|end| end.map_or(Text::EMPTY, |waypoint| waypoint.ident)),
                waypoints,
                distance,
                total: distance,
                track: match places {
                    [Some(from), Some(to)] => Direction::new(from.course_deg(to)).ok(),
                    _ => None,
                },
                safe: None,
                sun: None,
                beside: [None; 2],
            }
        }
        Stretch::Plan(part) => along(stretch, part, suite),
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
fn along(stretch: Stretch, part: PlanPart, suite: &Suite) -> StretchFacts {
    let flown = &suite.fms.navigator.flown;
    let plan = &flown.plan;
    let figures = flown.listed(&suite.unflown_legs(flown));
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
        let total = end(flown).and_then(|place| figures.get(place));
        let total = miles(total.and_then(|figures| figures.total_nm));
        return StretchFacts {
            stretch,
            part: Some(PlanPart::Whole),
            names: plan
                .ends()
                .map(|end| end.map_or(Text::EMPTY, |point| crate::stations::cut(&point.ident))),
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

/// The place at which the plan ends: behind the missed approach point lies only what is flown
/// when the aircraft does not land.
fn end(flown: &Navigation) -> Option<usize> {
    let legs = flown.plan.legs.iter().enumerate();
    let mut ahead = legs.skip(flown.active_index().unwrap_or_default());
    let is_missed = |(_, leg): &(usize, &PlanLeg)| leg.role() == FixRole::MissedApproachPoint;
    let has_goal = |(_, leg): &(usize, &PlanLeg)| goal(leg).is_some();
    let last = ahead.clone().rfind(has_goal);
    ahead.find(is_missed).or(last).map(|(place, _)| place)
}
