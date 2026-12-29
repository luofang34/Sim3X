//! The flight plan at the navigator and at the display.
//!
//! There is one plan of the external navigator, and the display's suite has it with the guidance
//! along it. The unit is told what it shows of that plan, and what its crew asks for there is done
//! to it as the same request at the display is. So neither screen can show another plan than the
//! other.

mod guidance;
mod holds;

use alloc::vec::Vec;

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, NavCommand};
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::legs::Path;
use sim3x_avionics::navdata::{NavDb, NavPoint};
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::suite::fms::{
    self, LegKind, Navigation, NavigatorCommand, NavigatorMessage, PlanCommand, PlanEdit, PlanLeg,
    leg_name,
};
use sim3x_avionics::suite::nav::{NAVIGATOR_RECEIVER, NavSource};
use sim3x_lines::{Direction, Miles, Seconds};
use sim3x_navigator::{
    ActiveRow, Apart, Beside, CourseSource, PLAN_ROWS, ParallelTrack, Plan, PlanPoint, PlanRequest,
    PlanRow, PointName, RowKind, Text, Waypoint,
};

use self::holds::{crew_hold, side};
use crate::Stack;
use crate::procedures;
use crate::stations::{cut, find, waypoint, waypoint_kind};

/// What stands under the fix of a hold. The words are assumed.
const HOLD: &str = "Holding pattern";

impl Stack {
    /// What the navigator is to be told of its plan, which `suite` has. None without the unit.
    #[must_use]
    pub fn plan(&self, suite: &Suite) -> Option<Plan> {
        let unit = self.navigator()?;
        Some(shown(suite, unit.plan_from(), unit.parallel_track()))
    }

    /// Has `suite` do what the crew has asked of the plan at the navigator since this was last
    /// called. The unit shows it if that cannot be done.
    pub fn work_plan(&mut self, suite: &mut Suite, db: &dyn NavDb) {
        let asked = self.navigator_mut().and_then(|unit| unit.take_request());
        let Some(request) = asked else {
            return;
        };
        let done =
            command(request, suite, db).and_then(|command| suite.command_with(command, db, self));
        if done.is_err()
            && let Some(unit) = self.navigator_mut()
        {
            unit.refuse_request();
        }
    }
}

/// The rows of the plan in `suite` that stand from the place `from` on, and what is known of the
/// whole. The crew looks at the course `track` beside it.
fn shown(suite: &Suite, from: usize, track: Option<ParallelTrack>) -> Plan {
    let flown = &suite.fms.navigator.flown;
    let kind = flown.leg.as_ref().map(|leg| leg.kind);
    let direct = flown
        .leg
        .as_ref()
        .filter(|leg| leg.kind == LegKind::DirectTo)
        .and_then(|leg| leg.to.point());
    // Away from the plan nothing stands beside its points (190-01004-03 Rev. P, sec. 5.6).
    let figures = match direct {
        Some(_) => Vec::new(),
        None => flown.listed(&suite.unflown_legs(flown)),
    };
    let mut rows = [None; PLAN_ROWS];
    let legs = flown.plan.legs.iter().enumerate().skip(from);
    for (row, (place, leg)) in rows.iter_mut().zip(legs) {
        let figures = figures.get(place).copied().unwrap_or_default();
        let miles = |nm: Option<f64>| Miles::new(nm?).ok();
        *row = Some(PlanRow {
            ident: ident(leg, suite),
            name: name(leg),
            kind: row_kind(leg),
            waypoint: goal(leg),
            track: figures
                .course_deg
                .and_then(|deg| Direction::new(wrap_360(deg)).ok()),
            distance: miles(figures.nm),
            total: miles(figures.total_nm),
            // The leg beside the plan begins at such a point as well (fig. 4-52).
            is_beside: flown.is_beside(place) || flown.is_beside(place.saturating_add(1)),
        });
    }
    let name_of = |point: &NavPoint| cut(&point.ident);
    Plan {
        ends: flown
            .plan
            .ends()
            .map(|end| end.map_or(Text::EMPTY, name_of)),
        count: flown.plan.legs.len(),
        from,
        rows,
        active: flown.active_index().map(|place| ActiveRow {
            place,
            is_direct: matches!(kind, Some(LegKind::DirectToPlan(_))),
        }),
        direct: direct.and_then(waypoint),
        airport: from_airport(flown, suite),
        beside: beside(suite, track),
        is_hold_expired: suite
            .fms
            .navigator
            .messages
            .contains(&NavigatorMessage::HoldExpired),
    }
}

/// What there is of a course beside the plan of `suite`, of which the crew looks at `track`.
fn beside(suite: &Suite, track: Option<ParallelTrack>) -> Beside {
    let unit = &suite.fms.navigator;
    if unit.flown.parallel().is_some() {
        let left_s = unit.advice.parallel_ends_s;
        return Beside::Flown(left_s.and_then(|left_s| Seconds::new(left_s).ok()));
    }
    let could_be = track.is_some_and(|track| unit.flown.could_fly_beside(course_of(track)));
    if could_be {
        Beside::Possible
    } else {
        Beside::Impossible
    }
}

/// `track` in the terms of the display.
fn course_of(track: ParallelTrack) -> fms::ParallelTrack {
    fms::ParallelTrack {
        side: side(track.side),
        nm: f64::from(track.miles),
    }
}

/// Where the aircraft is from the last airport of the plan `flown`.
fn from_airport(flown: &Navigation, suite: &Suite) -> Option<Apart> {
    let here = suite.sensed.navigator.fix.as_ref()?.at;
    let airport = flown.plan.destination()?.at;
    Some(Apart {
        direction: Direction::new(wrap_360(airport.course_deg(here))).ok()?,
        distance: Miles::new(airport.distance_nm(here)).ok()?,
    })
}

/// What the row of `leg` is called, by which a request finds it again.
fn ident(leg: &PlanLeg, suite: &Suite) -> PointName {
    let name = leg_name(leg.leg(), suite.flight.variation_deg);
    // A radial at which a leg ends has such a sign as well.
    if leg.is_along_track() {
        point_name(&name)
    } else {
        cut(&name)
    }
}

/// What a waypoint is called. The unit has a gap before its distance from another (fig. 4-15).
fn point_name(name: &str) -> PointName {
    cut(&name.replace('-', " -").replace('+', " +"))
}

fn name(leg: &PlanLeg) -> Text<24> {
    if leg.is_hold() {
        return cut(HOLD);
    }
    leg.ends_at().map_or(Text::EMPTY, |point| cut(&point.name))
}

fn row_kind(leg: &PlanLeg) -> RowKind {
    if leg.is_hold() {
        return RowKind::Hold;
    }
    if leg.is_along_track() {
        return RowKind::AlongTrack;
    }
    leg.ends_at().map_or(RowKind::Leg, |point| {
        RowKind::Waypoint(waypoint_kind(point.kind))
    })
}

/// The waypoint at the end of `leg` to which the aircraft can fly direct. There is none for a
/// hold and a course reversal (190-01004-03 Rev. P, sec. 5.2).
fn goal(leg: &PlanLeg) -> Option<Waypoint> {
    let goes_round = matches!(leg.leg().path(), Path::Hold { .. } | Path::Reversal { .. });
    leg.ends_at().filter(|_| !goes_round).and_then(waypoint)
}

/// `request` in the terms of the display.
fn command(request: PlanRequest, suite: &Suite, db: &dyn NavDb) -> Result<Command, Refusal> {
    let flown = &suite.fms.navigator.flown;
    let place = |point: PlanPoint| place(point, flown, suite);
    let known = |waypoint| find(waypoint, flown, db).ok_or(Refusal::NoSuchWaypoint);
    let insert = |place: usize, waypoint: Waypoint| {
        let point = known(waypoint)?;
        Ok::<_, Refusal>(PlanCommand::Edit(PlanEdit::Insert(place, point.into())))
    };
    let magnetic = |course: Direction| wrap_360(course.get() - suite.flight.variation_deg);
    let asked = match request {
        PlanRequest::Append(waypoint) => insert(flown.plan.legs.len(), waypoint)?,
        PlanRequest::InsertBefore(point, waypoint) => insert(place(point)?, waypoint)?,
        PlanRequest::InsertAfter(point, waypoint) => {
            insert(place(point)?.saturating_add(1), waypoint)?
        }
        PlanRequest::AlongTrack(point, nm) => {
            PlanCommand::Edit(PlanEdit::AlongTrack(place(point)?, nm))
        }
        PlanRequest::Remove(point) => PlanCommand::Edit(PlanEdit::Remove(place(point)?)),
        PlanRequest::Activate(point) => PlanCommand::ActivateLeg(place(point)?),
        PlanRequest::Invert => PlanCommand::Edit(PlanEdit::Invert),
        PlanRequest::Delete => PlanCommand::Clear,
        PlanRequest::HoldAt(point, hold) => {
            let place = place(point)?;
            let leg = flown.plan.legs.get(place);
            let at = leg.and_then(PlanLeg::ends_at).map(|point| point.at);
            let hold = crew_hold(hold, at.ok_or(Refusal::NoSuchWaypoint)?, suite, db)?;
            PlanCommand::Edit(PlanEdit::Hold(place, hold))
        }
        PlanRequest::DirectTo(waypoint, course, hold) => {
            let point = known(waypoint)?;
            let course = course.map(magnetic);
            match hold {
                Some(hold) => {
                    let hold = crew_hold(hold, point.at, suite, db)?;
                    PlanCommand::DirectToHold(point.into(), course, hold)
                }
                None => PlanCommand::DirectTo(point.into(), course),
            }
        }
        PlanRequest::LeaveDirect => PlanCommand::CancelDirect,
        PlanRequest::Hold(course) => PlanCommand::Obs(Some(magnetic(course))),
        PlanRequest::Release => PlanCommand::Obs(None),
        PlanRequest::Suspend => PlanCommand::Suspend,
        PlanRequest::Resume => PlanCommand::Resume,
        PlanRequest::Parallel(track) => PlanCommand::Parallel(track.map(course_of)),
        PlanRequest::Follow(source) => return follow(source, suite),
        PlanRequest::Procedure(request) => return Ok(procedures::command(request)),
    };
    Ok(Command::Navigator(NavigatorCommand::Plan(asked)))
}

/// Has the needle of the display follow `source`. That needle is the one place where the choice
/// is kept, so both screens show the same.
fn follow(source: CourseSource, suite: &Suite) -> Result<Command, Refusal> {
    // Meanwhile the crew can have chosen another navigator at the display.
    if suite.navigator_needle().is_none() {
        return Err(Refusal::NoReference);
    }
    Ok(Command::Nav(NavCommand::Source(match source {
        CourseSource::Gps => NavSource::Gps,
        CourseSource::Receiver => NAVIGATOR_RECEIVER,
    })))
}

/// Where `point` stands in the plan, if it is still there: the display can have changed it
/// meanwhile.
fn place(point: PlanPoint, flown: &Navigation, suite: &Suite) -> Result<usize, Refusal> {
    let leg = flown.plan.legs.get(point.place);
    leg.filter(|leg| ident(leg, suite) == point.ident)
        .map(|_| point.place)
        .ok_or(Refusal::NoSuchWaypoint)
}
