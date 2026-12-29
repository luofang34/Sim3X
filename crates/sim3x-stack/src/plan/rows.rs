//! The rows of the plan as the navigator lists them: its legs, and its airways before theirs.

use alloc::vec::Vec;
use core::ops::Range;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::suite::fms::{FlightPlan, ListedLeg, PlanLeg};
use sim3x_lines::{Direction, Miles};
use sim3x_navigator::{AirwayRows, PLAN_ROWS, PlanPoint, PlanRow, PointName, RowKind};

use super::{goal, ident, name, row_kind};
use crate::stations::cut;

/// What a row of the list stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    /// The leg at a place.
    Leg(usize),
    /// The airway with these legs, before them.
    Head(Range<usize>),
}

/// The whole list.
#[derive(Debug)]
pub(super) struct Lines(Vec<Line>);

impl Lines {
    /// That of `plan`, with the airways as the unit wants them.
    pub(super) fn of(plan: &FlightPlan, airways: AirwayRows) -> Self {
        let mut lines = Vec::new();
        let mut place = 0;
        while place < plan.legs.len() {
            let airway = plan
                .airway_around(place)
                .filter(|_| airways != AirwayRows::Unmarked);
            let Some(legs) = airway else {
                lines.push(Line::Leg(place));
                place = place.saturating_add(1);
                continue;
            };
            place = legs.end;
            lines.push(Line::Head(legs.clone()));
            if airways == AirwayRows::Whole {
                lines.extend(legs.map(Line::Leg));
            }
        }
        Self(lines)
    }

    pub(super) fn count(&self) -> usize {
        self.0.len()
    }

    /// The row that stands for the leg at `place`: its own, or that of its airway.
    pub(super) fn of_leg(&self, place: usize) -> usize {
        let own = |line: &Line| *line == Line::Leg(place);
        let around = |line: &Line| matches!(line, Line::Head(legs) if legs.contains(&place));
        let mut lines = self.0.iter();
        let own = lines.position(own);
        own.or_else(|| self.0.iter().position(around))
            .unwrap_or(place)
    }

    /// The rows from the one at `from` on, with `figures` beside the legs.
    pub(super) fn rows(
        &self,
        from: usize,
        figures: &[ListedLeg],
        suite: &Suite,
    ) -> [Option<PlanRow>; PLAN_ROWS] {
        let mut lines = self.0.iter().skip(from);
        core::array::from_fn(|_| match lines.next()? {
            Line::Leg(place) => {
                let figures = figures.get(*place).copied().unwrap_or_default();
                leg(*place, figures, suite)
            }
            Line::Head(legs) => airway(legs, suite),
        })
    }
}

fn leg(place: usize, figures: ListedLeg, suite: &Suite) -> Option<PlanRow> {
    let flown = &suite.fms.navigator.flown;
    let leg = flown.plan.legs.get(place)?;
    let miles = |nm: Option<f64>| Miles::new(nm?).ok();
    Some(PlanRow {
        place,
        ident: ident(leg, suite),
        name: name(leg),
        kind: row_kind(leg),
        waypoint: goal(leg),
        is_under_head: flown.plan.airway_at(place).is_some(),
        track: figures
            .course_deg
            .and_then(|deg| Direction::new(wrap_360(deg)).ok()),
        distance: miles(figures.nm),
        total: miles(figures.total_nm),
        // The leg beside the plan begins at such a point as well (fig. 4-52).
        is_beside: flown.is_beside(place) || flown.is_beside(place.saturating_add(1)),
    })
}

fn airway(legs: &Range<usize>, suite: &Suite) -> Option<PlanRow> {
    let plan = &suite.fms.navigator.flown.plan;
    let entry = plan
        .airway_entry(legs.start)
        .and_then(|place| plan.legs.get(place));
    Some(PlanRow {
        place: legs.start,
        ident: exit(legs, suite)?,
        name: cut(plan.airway_at(legs.start)?),
        kind: RowKind::Airway { legs: legs.len() },
        waypoint: entry.and_then(goal),
        is_under_head: false,
        track: None,
        distance: None,
        total: None,
        is_beside: false,
    })
}

/// The point where the airway over `legs` is left, by which a request finds it again.
fn exit(legs: &Range<usize>, suite: &Suite) -> Option<PointName> {
    let all = suite.fms.navigator.flown.plan.legs.get(legs.clone())?;
    let last = all.iter().rev().find(|leg: &&PlanLeg| !leg.is_hold())?;
    Some(ident(last, suite))
}

/// The place in the plan of the first leg of the airway with the row `point`, if it is still
/// there.
pub(super) fn place_of_airway(point: PlanPoint, suite: &Suite) -> Result<usize, Refusal> {
    let plan = &suite.fms.navigator.flown.plan;
    let legs = plan.airway_around(point.place);
    let is_it =
        |legs: &Range<usize>| legs.start == point.place && exit(legs, suite) == Some(point.ident);
    let legs = legs.filter(is_it).ok_or(Refusal::NoSuchWaypoint)?;
    Ok(legs.start)
}
