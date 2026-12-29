//! The rows of the plan as the navigator lists them: its legs, and before theirs its airways and
//! its procedures.

use alloc::vec::Vec;
use core::ops::Range;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::suite::fms::{FlightPlan, ListedLeg};
use sim3x_lines::{Direction, Miles};
use sim3x_navigator::{
    AirwayRows, PLAN_ROWS, PlanPoint, PlanRow, PointName, ProcedureKind, RowKind, Text,
};

use super::fixes::fix_in_row;
use super::{course, goal, ident_at, name, row_kind};
use crate::procedures::kind_of;
use crate::stations::cut;

/// What a row of the list stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    /// The leg at a place.
    Leg(usize),
    /// The airway with these legs, before them.
    Airway(Range<usize>),
    /// The procedure that begins with the leg at a place, before it.
    Procedure(ProcedureKind, usize),
}

/// The whole list.
#[derive(Debug)]
pub(super) struct Lines(Vec<Line>);

impl Lines {
    /// That of `plan`, with the airways as the unit wants them.
    pub(super) fn of(plan: &FlightPlan, airways: AirwayRows) -> Self {
        let is_marked = airways != AirwayRows::Unmarked;
        let begins = ProcedureKind::ALL.map(|kind| (kind, begin_of(plan, kind)));
        let mut lines = Vec::new();
        let mut place = 0;
        while place < plan.legs.len() {
            let here = begins.iter().filter(|(_, begin)| *begin == Some(place));
            let here = here.map(|(kind, _)| Line::Procedure(*kind, place));
            lines.extend(here.filter(|_| is_marked));
            let airway = plan.airway_around(place).filter(|_| is_marked);
            let Some(legs) = airway else {
                lines.push(Line::Leg(place));
                place = place.saturating_add(1);
                continue;
            };
            place = legs.end;
            lines.push(Line::Airway(legs.clone()));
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
        let around = |line: &Line| matches!(line, Line::Airway(legs) if legs.contains(&place));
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
            Line::Airway(legs) => airway(legs, suite),
            Line::Procedure(kind, place) => Some(procedure(*kind, *place)),
        })
    }
}

/// The place in `plan` before which the row of its procedure of `kind` stands. A point that the
/// crew has put on the way to the first one is below the row, as it is on an airway; that is
/// assumed.
fn begin_of(plan: &FlightPlan, kind: ProcedureKind) -> Option<usize> {
    let first = plan.begin_of(kind_of(kind))?;
    let before = plan.legs.iter().take(first).rev();
    let along = before.take_while(|leg| leg.is_along_track()).count();
    Some(first.saturating_sub(along))
}

fn leg(place: usize, figures: ListedLeg, suite: &Suite) -> Option<PlanRow> {
    let flown = &suite.fms.navigator.flown;
    let leg = flown.plan.legs.get(place)?;
    let miles = |nm: Option<f64>| Miles::new(nm?).ok();
    Some(PlanRow {
        place,
        ident: ident_at(&flown.plan, place, suite)?,
        name: name(leg),
        kind: row_kind(leg),
        fix: fix_in_row(&flown.plan, place),
        course: course(leg),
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
        fix: None,
        course: None,
        waypoint: entry.and_then(goal),
        is_under_head: false,
        track: None,
        distance: None,
        total: None,
        is_beside: false,
    })
}

/// What the procedure is called is [told](sim3x_navigator::Procedures) by itself.
const fn procedure(kind: ProcedureKind, place: usize) -> PlanRow {
    PlanRow {
        place,
        ident: Text::EMPTY,
        name: Text::EMPTY,
        kind: RowKind::Procedure(kind),
        fix: None,
        course: None,
        waypoint: None,
        is_under_head: false,
        track: None,
        distance: None,
        total: None,
        is_beside: false,
    }
}

/// The point where the airway over `legs` is left, by which a request finds it again. A hold
/// there has the same name.
fn exit(legs: &Range<usize>, suite: &Suite) -> Option<PointName> {
    let plan = &suite.fms.navigator.flown.plan;
    ident_at(plan, legs.end.checked_sub(1)?, suite)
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
