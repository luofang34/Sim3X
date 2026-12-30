//! The plan while the crew of the navigator changes it on the map (190-01004-03 Rev. P,
//! "Graphically Edit Flight Plan Mode").
//!
//! The changes are made to a copy of all that the navigator flies. So the map shows with each of
//! them how the aircraft would fly, and only 'Done' has the suite do them.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::array;

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{NavDb, NavPoint};
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::suite::fms::{
    Here, LegKind, Navigation, NavigationDraft, NavigatorCommand, PlanEdit, PlanLeg, off_leg_nm,
};
use sim3x_navigator::{
    EditRequest, NAMED, OFFERED, Offered, PlanInChange, PointName, Pointing, Spot,
};

use crate::Stack;
use crate::stations::{Stations, cut, place_on_earth, waypoint};

/// The changed plan, and what the crew does to it now.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanOnMap {
    draft: NavigationDraft,
    /// Several waypoints lie where the crew has put something.
    offered: Option<Several>,
    /// What lies where the finger came down, with the question for it.
    held: Option<(Pointing, Option<Held>)>,
}

/// Waypoints of which the crew has to choose one.
#[derive(Debug, Clone, PartialEq)]
struct Several {
    at: Spot,
    points: Vec<NavPoint>,
    goes: Goes,
}

/// Where something goes that the crew puts into the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Goes {
    /// Before the leg at this place, or behind the last one.
    Before(usize),
    /// Where this leg ended until now.
    InsteadOf(usize),
}

/// What of the plan a finger has hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    /// A leg.
    Leg(usize),
    /// The waypoint at which this leg ends.
    Waypoint(usize),
}

impl PlanOnMap {
    fn of(flown: &Navigation) -> Self {
        Self {
            draft: NavigationDraft::of(flown),
            offered: None,
            held: None,
        }
    }

    /// What the navigator would fly.
    #[must_use]
    pub const fn navigation(&self) -> &Navigation {
        self.draft.tried()
    }

    /// The two places from which lines lead to the finger that pulls something of the plan. One of
    /// them can be unknown.
    #[must_use]
    pub fn pulled(&self) -> [Option<LatLon>; 2] {
        let navigation = self.draft.tried();
        let place = |index: usize| navigation.plan.legs.get(index)?.place();
        let flown = navigation.leg.as_ref();
        // A leg that is flown direct begins where the crew chose that.
        let begin = |index: usize| match flown {
            Some(leg) if leg.kind == LegKind::DirectToPlan(index) => leg.from,
            _ => place(index.checked_sub(1)?),
        };
        match self.held.and_then(|(_, held)| held) {
            Some(Held::Leg(index)) => [begin(index), place(index)],
            Some(Held::Waypoint(index)) => [begin(index), place(index.saturating_add(1))],
            None => [None; 2],
        }
    }

    /// What of the plan lies at the place that is `asked` for. A waypoint comes before the legs
    /// that meet there.
    fn at(&self, asked: Pointing) -> Option<Held> {
        let navigation = self.draft.tried();
        let at = place_on_earth(&asked.at);
        let near = |nm: f64| (nm <= asked.within_nm).then_some(nm);
        let ends = navigation.plan.legs.iter().map(PlanLeg::place).enumerate();
        let waypoint = ends
            .filter_map(|(index, end)| Some((index, near(at.distance_nm(end?))?)))
            .min_by(|(_, one), (_, other)| one.total_cmp(other));
        let leg = || navigation.leg_near(|from, to| near(off_leg_nm(at, [from, to])));
        waypoint
            .map(|(index, _)| Held::Waypoint(index))
            .or_else(|| leg().map(Held::Leg))
    }

    /// Puts what the map shows at `there` into the plan. Whether anything is there.
    fn put(
        &mut self,
        (there, goes): (Pointing, Goes),
        suite: &Suite,
        stations: &Stations,
        db: &dyn NavDb,
    ) -> Result<bool, Refusal> {
        let plan = &self.draft.tried().plan;
        let mut points = stations.points_there(there, plan, &suite.fms.user_points);
        let is_there = !points.is_empty();
        if let Goes::Before(index) = goes {
            // Those are there already.
            points.retain(|point| !plan.stands_at(index, point));
        }
        match &points[..] {
            [] if is_there => Ok(true),
            [] => self.lead_along((there, goes), suite, stations, db),
            [point] => {
                let point = point.clone();
                self.enter(point, goes, suite, db)?;
                Ok(true)
            }
            _ => {
                self.offered = Some(Several {
                    at: there.at,
                    points,
                    goes,
                });
                Ok(true)
            }
        }
    }

    /// Leads the plan along the airway that the map shows `there`. Whether there is one.
    fn lead_along(
        &mut self,
        (there, goes): (Pointing, Goes),
        suite: &Suite,
        stations: &Stations,
        db: &dyn NavDb,
    ) -> Result<bool, Refusal> {
        let Some(leg) = stations.airway_there(there) else {
            return Ok(false);
        };
        let mut plan = self.draft.tried().plan.clone();
        let edits = match goes {
            // The leg that was pulled leads along it already.
            Goes::Before(index) if plan.airway_at(index) == Some(leg.route.as_str()) => {
                return Ok(true);
            }
            Goes::Before(index) => plan.along_airway(index, leg, db),
            Goes::InsteadOf(index) => {
                let mut edits = Vec::from([PlanEdit::Remove(index)]);
                plan.edit(PlanEdit::Remove(index), db)?;
                edits.extend(plan.along_airway(index, leg, db));
                edits
            }
        };
        self.draft.step(edits, here(suite), db)?;
        Ok(true)
    }

    fn enter(
        &mut self,
        point: NavPoint,
        goes: Goes,
        suite: &Suite,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let edits = match goes {
            Goes::Before(index) => Vec::from([PlanEdit::Insert(index, Box::new(point))]),
            // It can be a waypoint beside that one, of which only one stays. So the old one goes
            // first.
            Goes::InsteadOf(index) => Vec::from([
                PlanEdit::Remove(index),
                PlanEdit::Insert(index, Box::new(point)),
            ]),
        };
        self.draft.step(edits, here(suite), db)
    }

    /// Lets go at `to` of what lies at `from`.
    fn pull(
        &mut self,
        [from, to]: [Pointing; 2],
        suite: &Suite,
        stations: &Stations,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let Some(held) = self.at(from) else {
            return Ok(());
        };
        let is_near = self.at(to) == Some(held);
        if is_near && matches!(held, Held::Waypoint(_)) {
            return Ok(());
        }
        let goes = match held {
            Held::Leg(index) => Goes::Before(index),
            Held::Waypoint(index) => Goes::InsteadOf(index),
        };
        if self.put((to, goes), suite, stations, db)? || is_near {
            return Ok(());
        }
        // Nothing is there: what was pulled goes out of the plan (sec. 8.3.3.3).
        let is_on_airway = |index: usize| self.draft.tried().plan.airway_at(index).is_some();
        let edit = match held {
            Held::Waypoint(index) => PlanEdit::Remove(index),
            Held::Leg(index) if is_on_airway(index) => PlanEdit::RemoveAirway(index),
            Held::Leg(_) => return Ok(()),
        };
        self.draft.step(Vec::from([edit]), here(suite), db)
    }

    fn work(
        &mut self,
        request: EditRequest,
        suite: &Suite,
        stations: &Stations,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let offered = self.offered.take();
        match request {
            EditRequest::Enter(there) => {
                let end = Goes::Before(self.draft.tried().plan.legs.len());
                self.put((there, end), suite, stations, db)?;
                Ok(())
            }
            EditRequest::Pull(from, to) => self.pull([from, to], suite, stations, db),
            EditRequest::Choose(nth) => {
                let several = offered.ok_or(Refusal::NoSuchWaypoint)?;
                let point = several.points.into_iter().nth(nth);
                self.enter(
                    point.ok_or(Refusal::NoSuchWaypoint)?,
                    several.goes,
                    suite,
                    db,
                )
            }
            EditRequest::Undo => self.draft.undo(here(suite), db),
            EditRequest::Done => Ok(()),
        }
    }
}

fn here(suite: &Suite) -> Here {
    suite.fms.navigator.here(suite.flight.variation_deg)
}

impl Stack {
    /// The plan as the crew changes it on the map of the navigator now. None if it does not.
    #[must_use]
    pub fn plan_on_map(&self) -> Option<&PlanOnMap> {
        self.navigator.as_ref()?.on_map.as_deref()
    }

    pub(super) fn work_on_map(
        &mut self,
        request: EditRequest,
        suite: &mut Suite,
        stations: &Stations,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let own = self.navigator.as_mut().ok_or(Refusal::NoSuchPlan)?;
        let begun = || Box::new(PlanOnMap::of(&suite.fms.navigator.flown));
        let on_map = own.on_map.get_or_insert_with(begun);
        on_map.work(request, suite, stations, db)?;
        if request != EditRequest::Done {
            return Ok(());
        }
        for command in on_map.draft.commands().to_vec() {
            let command = Command::Navigator(NavigatorCommand::Plan(command));
            suite.command_with(command, db, self)?;
        }
        Ok(())
    }

    /// Keeps the changed plan as long as the crew works on it, beside the one of `suite` that goes
    /// on. Whether its changes could stay.
    pub(super) fn follow_plan_on_map(&mut self, suite: &Suite, db: &dyn NavDb) -> bool {
        let Some(own) = &mut self.navigator else {
            return true;
        };
        let unit = &own.main.unit;
        if !unit.edits_on_map() {
            own.on_map = None;
            return true;
        }
        let flown = &suite.fms.navigator.flown;
        let begun = || Box::new(PlanOnMap::of(flown));
        let on_map = own.on_map.get_or_insert_with(begun);
        let is_same = on_map.draft.follow(flown, here(suite), db);
        if !is_same {
            // They were waypoints for a plan that is gone.
            on_map.offered = None;
        }
        suite.keep_lines_along(on_map.draft.tried_mut());
        let finger = unit.asks_edited().and_then(|asked| asked.finger);
        on_map.held = finger.map(|there| (there, on_map.at(there)));
        is_same
    }

    /// What the navigator wants to know of that plan.
    pub(crate) fn plan_in_change(&self) -> Option<PlanInChange> {
        let asked = self.navigator()?.asks_edited()?;
        let on_map = self.plan_on_map()?;
        let plan = &on_map.draft.tried().plan;
        let count = plan.points().count();
        // The first one, and as many of the last ones as there is room for.
        let left_out = count.saturating_sub(NAMED);
        let points = plan.points().enumerate();
        let named = points.filter(|(nth, _)| *nth == 0 || *nth > left_out);
        let mut names = named.map(|(_, point)| cut(&point.ident));
        let held = on_map
            .held
            .filter(|(there, _)| asked.finger == Some(*there));
        Some(PlanInChange {
            asked,
            is_held: held.is_some_and(|(_, held)| held.is_some()),
            count,
            names: array::from_fn(|_| names.next().unwrap_or(PointName::EMPTY)),
            is_changed: on_map.draft.is_changed(),
            has_way_back: on_map.draft.has_way_back(),
            offered: on_map.offered.as_ref().map(Several::told),
        })
    }
}

impl Several {
    fn told(&self) -> Offered {
        let mut waypoints = self.points.iter().filter_map(waypoint);
        Offered {
            at: self.at,
            waypoints: array::from_fn::<_, OFFERED, _>(|_| waypoints.next()),
        }
    }
}
