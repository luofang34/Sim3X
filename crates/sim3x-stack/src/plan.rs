//! The flight plan at the navigator and at the display.
//!
//! There is one plan of the external navigator, and the display's suite has it with the guidance
//! along it. The unit is told what it shows of that plan, and what its crew asks for there is done
//! to it as the same request at the display is. So neither screen can show another plan than the
//! other.

mod catalog;
mod descent;
mod fixes;
mod guidance;
mod holds;
mod on_map;
mod rows;
mod stretch;
mod user;

use alloc::vec::Vec;

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, NavCommand};
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::legs::{End, Path};
use sim3x_avionics::navdata::{NavDb, NavPoint};
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::suite::fms::{
    self, FlightPlan, LegKind, ListedLeg, Navigation, NavigatorCommand, NavigatorMessage,
    PlanCommand, PlanEdit, PlanLeg,
};
use sim3x_avionics::suite::nav::{NAVIGATOR_RECEIVER, NavSource};
use sim3x_lines::{Direction, Miles, Seconds};
use sim3x_navigator::{
    ActiveRow, AirwayAt, Apart, Beside, CourseBy, CourseSource, HoldAt, LegCourse, Navigator,
    ParallelEnd, ParallelLimit, ParallelTrack, Plan, PlanPoint, PlanRequest, PointName, RowKind,
    Text, Waypoint,
};

pub(crate) use self::holds::hold_at;
use self::holds::{crew_hold, side};
use self::rows::{Lines, place_of_airway};
use crate::Stack;
use crate::procedures;
use crate::stations::{Stations, cut, find, waypoint, waypoint_kind};

pub(crate) use fixes::fix_in_row;
pub use on_map::PlanOnMap;
pub(crate) use rows::begins;

/// What stands under the fix of a hold. The words are assumed.
const HOLD: &str = "Holding pattern";

impl Stack {
    /// What the navigator is to be told of its plan, which `suite` has. None without the unit.
    #[must_use]
    pub fn plan(&self, suite: &Suite) -> Option<Plan> {
        let unit = self.navigator()?;
        Some(Plan {
            stretch: self.stretch(suite),
            ..shown(suite, unit)
        })
    }

    /// Has `suite` do what the crew has asked of the plan at the navigator since this was last
    /// called. The unit shows it if that cannot be done. What lies on its map the `stations` know,
    /// where the crew changes the plan on that.
    pub fn work_plan(&mut self, suite: &mut Suite, stations: &Stations, db: &dyn NavDb) {
        if let Some(own) = self.navigator.as_mut()
            && let Some(request) = own.main.unit.take_checklist_request()
            && let Some(lists) = suite.checks.lists()
        {
            own.checklists.apply(lists, request);
        }
        let done = self.work_request(suite, stations, db);
        // With 'Done' the page is gone, so what was asked comes first.
        let is_same = self.follow_plan_on_map(suite, db);
        if (done.is_err() || !is_same)
            && let Some(unit) = self.navigator_mut()
        {
            unit.refuse_request();
        }
    }

    fn work_request(
        &mut self,
        suite: &mut Suite,
        stations: &Stations,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let asked = self
            .navigator_mut()
            .and_then(|unit| Some((unit.take_request()?, unit.request_for())));
        let Some((request, stored)) = asked else {
            return Ok(());
        };
        let now_s = self.reminds_by(suite.sensed.utc_s);
        match (request, stored) {
            (PlanRequest::OnMap(request), _) => self.work_on_map(request, suite, stations, db),
            (PlanRequest::Catalog(request), _) => self.work_catalog(request, suite, db),
            (PlanRequest::User(request), _) => self.work_user(request, suite, db),
            (request, Some(number)) => self.change_stored(number, request, suite, db),
            (request, None) => {
                command(request, &suite.fms.navigator.flown.plan, (suite, now_s), db)
                    .and_then(|command| suite.command_with(command, db, self))
            }
        }
    }
}

/// The rows of the plan in `suite` that `unit` wants, and what is known of the whole but for the
/// stretch that the crew plans.
fn shown(suite: &Suite, unit: &Navigator) -> Plan {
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
    let from = unit.plan_from();
    let lines = Lines::of(&flown.plan, unit.airway_rows());
    let mut plan = told(&flown.plan, (&lines, from), &figures, suite);
    // The leg beside the plan begins at such a point as well (fig. 4-52).
    let is_beside =
        |place: usize| flown.is_beside(place) || flown.is_beside(place.saturating_add(1));
    for row in plan.rows.iter_mut().flatten().filter(|row| !row.is_head()) {
        row.is_beside = is_beside(row.place);
    }
    Plan {
        active: flown.active_index().map(|place| ActiveRow {
            place,
            line: lines.of_leg(place),
            waypoint: flown.plan.legs.get(place).and_then(goal),
            is_direct: matches!(kind, Some(LegKind::DirectToPlan(_))),
        }),
        direct: direct.and_then(waypoint),
        airport: from_airport(flown, suite),
        procedures: procedures::flown(suite),
        beside: beside(suite, unit.parallel_track()),
        is_hold_expired: suite
            .fms
            .navigator
            .messages
            .contains(&NavigatorMessage::HoldExpired),
        descent: descent::target(unit.descent_point(), flown, &figures, suite),
        ..plan
    }
}

/// `plan` as the navigator is told it while nobody flies it: its `lines` from the one at `from`
/// on, with `figures` beside its legs.
fn told(
    plan: &FlightPlan,
    (lines, from): (&Lines, usize),
    figures: &[ListedLeg],
    suite: &Suite,
) -> Plan {
    let name_of = |point: &NavPoint| cut(&point.ident);
    Plan {
        ends: plan.ends().map(|end| end.map_or(Text::EMPTY, name_of)),
        count: plan.legs.len(),
        lines: lines.count(),
        from,
        rows: lines.rows(from, figures, plan, suite),
        active: None,
        direct: None,
        airport: None,
        procedures: procedures::of(plan),
        beside: Beside::Impossible,
        is_hold_expired: false,
        descent: None,
        stretch: None,
    }
}

/// What there is of a course beside the plan of `suite`, of which the crew looks at `track`.
fn beside(suite: &Suite, track: Option<ParallelTrack>) -> Beside {
    let unit = &suite.fms.navigator;
    if unit.flown.parallel().is_some() {
        let limit = unit.messages.iter().find_map(|message| match message {
            NavigatorMessage::NoParallel(limit) => Some(*limit),
            _ => None,
        });
        let left = unit.advice.parallel_ends_s;
        let left = left.and_then(|left_s| Seconds::new(left_s).ok());
        return Beside::Flown(left.map(|left| ParallelEnd {
            left,
            limit: limit.map(limit_of),
        }));
    }
    let could_be = track.is_some_and(|track| unit.flown.could_fly_beside(course_of(track)));
    if could_be {
        Beside::Possible
    } else {
        Beside::Impossible
    }
}

/// `limit` in the terms of the unit.
const fn limit_of(limit: fms::ParallelLimit) -> ParallelLimit {
    match limit {
        fms::ParallelLimit::Leg => ParallelLimit::Leg,
        fms::ParallelLimit::Turn => ParallelLimit::Turn,
        fms::ParallelLimit::Approach => ParallelLimit::Approach,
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

/// What the row of the leg at `place` of `plan` is called, by which a request finds it again.
pub(crate) fn ident_at(plan: &FlightPlan, place: usize, suite: &Suite) -> Option<PointName> {
    let next = place.checked_add(1).and_then(|next| plan.legs.get(next));
    Some(ident(plan.legs.get(place)?, next, suite))
}

/// Where the `chosen` point stands now, of the `places` in `plan`. Several points can have one name:
/// the one that is nearest to the place of the chosen one is it, for legs before it may have come
/// and gone.
fn place_again(
    chosen: PlanPoint,
    places: impl Iterator<Item = usize>,
    plan: &FlightPlan,
    suite: &Suite,
) -> Option<usize> {
    places
        .filter(|place| ident_at(plan, *place, suite) == Some(chosen.ident))
        .min_by_key(|place| place.abs_diff(chosen.place))
}

/// The same for `leg`, behind which `next` is flown.
fn ident(leg: &PlanLeg, next: Option<&PlanLeg>, suite: &Suite) -> PointName {
    let name = fms::leg_end(leg, next, suite.flight.variation_deg);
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

/// What is flown on `leg` until it ends at no point.
pub(crate) fn course(leg: &PlanLeg) -> Option<LegCourse> {
    let (by, deg) = match leg.leg().path() {
        Path::Heading { deg } => (CourseBy::Heading, *deg),
        Path::Course { deg, .. } if leg.ends_at().is_none() => (CourseBy::Course, *deg),
        _ => return None,
    };
    Some(LegCourse {
        by,
        direction: Direction::new(wrap_360(deg)).ok()?,
        is_all: *leg.leg().end() == End::NextLeg,
    })
}

pub(crate) fn row_kind(leg: &PlanLeg) -> RowKind {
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

/// `request` for `plan` in the terms of the display, now that the navigator has the time `now_s`.
fn command(
    request: PlanRequest,
    plan: &FlightPlan,
    (suite, now_s): (&Suite, Option<f64>),
    db: &dyn NavDb,
) -> Result<Command, Refusal> {
    let place = |point: PlanPoint| place(point, plan, suite);
    let known = |waypoint| find(waypoint, plan, &suite.fms, db).ok_or(Refusal::NoSuchWaypoint);
    let insert = |place: usize, waypoint: Waypoint| {
        let point = known(waypoint)?;
        Ok::<_, Refusal>(PlanCommand::Edit(PlanEdit::Insert(place, point.into())))
    };
    let magnetic = |course: Direction| wrap_360(course.get() - suite.flight.variation_deg);
    let asked = match request {
        PlanRequest::Append(waypoint) => insert(plan.legs.len(), waypoint)?,
        PlanRequest::InsertBefore(point, waypoint) => insert(place(point)?, waypoint)?,
        PlanRequest::InsertAfter(point, waypoint) => {
            insert(place(point)?.saturating_add(1), waypoint)?
        }
        PlanRequest::AlongTrack(point, nm) => {
            PlanCommand::Edit(PlanEdit::AlongTrack(place(point)?, nm))
        }
        PlanRequest::Remove(point) => PlanCommand::Edit(PlanEdit::Remove(place(point)?)),
        PlanRequest::LoadAirway(at, airway, exit) => {
            let (route, exit) = (airway.as_str().into(), exit.as_str().into());
            PlanCommand::Edit(match at {
                AirwayAt::Behind(point) => PlanEdit::InsertAirway {
                    index: place(point)?,
                    route,
                    exit,
                },
                AirwayAt::Instead(airway) => PlanEdit::ReplaceAirway {
                    place: place_of_airway(airway, plan, suite)?,
                    route,
                    exit,
                },
            })
        }
        PlanRequest::RemoveAirway(airway) => PlanCommand::Edit(PlanEdit::RemoveAirway(
            place_of_airway(airway, plan, suite)?,
        )),
        PlanRequest::Activate(point) => PlanCommand::ActivateLeg(place(point)?),
        PlanRequest::Invert => PlanCommand::Edit(PlanEdit::Invert),
        PlanRequest::Delete => PlanCommand::Clear,
        PlanRequest::HoldAt(point, hold) => {
            let (_, hold) = hold_at((HoldAt::Point(point), hold), plan, (suite, now_s), db)?;
            PlanCommand::Edit(PlanEdit::Hold(place(point)?, hold))
        }
        PlanRequest::HoldHere(hold) => holds::hold_here(hold, (suite, now_s), db)?,
        PlanRequest::DirectTo(waypoint, course, hold) => {
            let point = known(waypoint)?;
            let course = course.map(magnetic);
            match hold {
                Some(hold) => {
                    let hold = crew_hold(hold, point.at, now_s, db)?;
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
        // These do nothing to a plan that is flown.
        PlanRequest::Catalog(_) | PlanRequest::User(_) | PlanRequest::OnMap(_) => {
            return Err(Refusal::NoSuchPlan);
        }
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

/// Where `point` stands in `plan`, if it is still there: the display can have changed it
/// meanwhile.
fn place(point: PlanPoint, plan: &FlightPlan, suite: &Suite) -> Result<usize, Refusal> {
    let ident = ident_at(plan, point.place, suite);
    ident
        .filter(|ident| *ident == point.ident)
        .map(|_| point.place)
        .ok_or(Refusal::NoSuchWaypoint)
}
