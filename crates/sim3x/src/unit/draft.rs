//! Changing a flight plan on the map: what has been changed so far, until it is saved.

use sim_glass::{MapProjection, Point, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::earth::{LatLon, wrap_180};
use sim3x_avionics::navdata::{NavDb, NavPoint};
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::suite::fms::PlanDraft;

use super::act::{Act, DraftAct, Page, PlanWindow, Popup, Tool};
use super::page::waypoints_at;
use super::planning::Worked;
use super::popup::storing;
use super::state::MapLook;
use super::{DisplayUnit, View};

/// How far from a leg a finger still takes hold of it, pixels.
const REACH_PX: f32 = 18.0;

/// A flight plan being changed on the map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Draft {
    pub(crate) worked: Worked,
    /// What the map looked at before.
    look: MapLook,
    /// The plan with the changes made so far. Saving asks the avionics for each.
    pub(crate) changes: PlanDraft,
    /// Several waypoints where the map was touched, for the pilot to say which.
    pub(crate) offered: Option<(LatLon, Vec<NavPoint>)>,
    /// The leg a finger is dragging, and where to.
    pub(crate) pulled: Option<(usize, LatLon)>,
}

impl Draft {
    fn new(worked: Worked, look: MapLook, suite: &Suite) -> Option<Self> {
        Some(Self {
            worked,
            look,
            changes: PlanDraft::of(worked.plan(suite)?.clone()),
            offered: None,
            pulled: None,
        })
    }

    /// Whether there is anything to save.
    pub(crate) fn changed(&self) -> bool {
        !self.changes.edits().is_empty()
    }

    /// The leg nearest to `at` on the screen, if a finger there touches it.
    fn leg_at(&self, map: &MapProjection, at: Point) -> Option<usize> {
        self.changes.plan().leg_near(|from, to| {
            let ends = [from, to].map(|end| map.project(end.lat_deg, end.lon_deg));
            let px = apart(at, ends);
            (px < REACH_PX).then_some(f64::from(px))
        })
    }

    fn insert(&mut self, point: NavPoint, db: &dyn NavDb) -> Result<(), Refusal> {
        self.changes.insert(point, db)?;
        self.offered = None;
        Ok(())
    }

    /// The middle of the plan and how far its waypoints are from it at most, nautical miles.
    fn extent(&self) -> Option<(LatLon, f64)> {
        let places = self.changes.plan().points().map(|point| point.at);
        let first = places.clone().next()?;
        let span = |of: fn(LatLon, LatLon) -> f64| {
            let offsets = places.clone().map(|at| of(at, first));
            let (low, high) = offsets.fold((0.0_f64, 0.0_f64), |(low, high), offset| {
                (low.min(offset), high.max(offset))
            });
            f64::midpoint(low, high)
        };
        let middle = LatLon::new(
            first.lat_deg + span(|at, first| at.lat_deg - first.lat_deg),
            wrap_180(first.lon_deg + span(|at, first| wrap_180(at.lon_deg - first.lon_deg))),
        );
        let farthest = places.clone().map(|at| at.distance_nm(middle));
        Some((middle, farthest.fold(0.0, f64::max)))
    }
}

/// How far `at` is from the line between `a` and `b`, pixels.
fn apart(at: Point, [a, b]: [Point; 2]) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let long = dx * dx + dy * dy;
    let along = if long > 0.0 {
        (((at.x - a.x) * dx + (at.y - a.y) * dy) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let near = pt(a.x + along * dx, a.y + along * dy);
    (at.x - near.x).hypot(at.y - near.y)
}

impl DisplayUnit {
    /// Does what the page that changes a plan on the map asks for.
    pub(super) fn draft(
        &mut self,
        act: DraftAct,
        suite: &Suite,
        db: &dyn NavDb,
        out: &mut Vec<Command>,
    ) {
        match act {
            DraftAct::Begin => self.begin_draft(suite),
            // The place touched comes with the finger.
            DraftAct::Touch => {}
            DraftAct::Insert(point) => self.draft_insert(*point, db),
            DraftAct::Save => {
                if let Some(draft) = &self.state.draft {
                    let edits = draft.changes.edits().iter().cloned();
                    out.extend(edits.map(|edit| draft.worked.edit(edit)));
                }
                self.leave_draft();
            }
            DraftAct::Cancel => self.leave_draft(),
        }
    }

    fn begin_draft(&mut self, suite: &Suite) {
        let state = &mut self.state;
        let Some(draft) = Draft::new(state.worked_on(), state.map.clone(), suite) else {
            return;
        };
        state.show(Page::Map);
        if let Some((middle, reach_nm)) = draft.extent() {
            state.map.show(middle, reach_nm);
        }
        state.draft = Some(draft);
    }

    /// Goes back to the page or the window of the plan.
    pub(super) fn leave_draft(&mut self) {
        let state = &mut self.state;
        let Some(draft) = state.draft.take() else {
            return;
        };
        state.map = draft.look;
        state.show(Page::Plan);
        if let Worked::Stored(index) = draft.worked {
            state.open(Popup::Tool(Tool::StoredPlans));
            state.open(Popup::Plan(PlanWindow::Stored(index)));
        }
    }

    fn draft_insert(&mut self, point: NavPoint, db: &dyn NavDb) {
        let Some(draft) = &mut self.state.draft else {
            return;
        };
        self.state.refused = match draft.insert(point, db) {
            Ok(()) => None,
            Err(refusal) => refusal.message(),
        };
    }

    /// The leg of the plan being changed that lies at `at`.
    pub(super) fn leg_under(&self, at: Point) -> Option<usize> {
        let map = self.projection?;
        self.state.draft.as_ref()?.leg_at(&map, at)
    }

    /// A finger drags a leg.
    pub(super) fn pull_leg(&mut self, leg: usize, at: Point) {
        let Some(map) = self.projection else { return };
        if let Some(draft) = &mut self.state.draft {
            let [lat, lon] = map.unproject(at);
            draft.pulled = Some((leg, LatLon::new(lat, lon)));
        }
    }

    /// A finger that dragged a leg lets go of it: it goes by way of what is there.
    pub(super) fn drop_leg(&mut self, suite: &Suite, db: &dyn NavDb) {
        let Some(map) = self.projection else { return };
        let Some(draft) = &mut self.state.draft else {
            return;
        };
        let Some((leg, at)) = draft.pulled.take() else {
            return;
        };
        let at = map.project(at.lat_deg, at.lon_deg);
        if map.rect.contains(at) {
            draft.changes.take_leg(Some(leg));
            self.enter_there(at, suite, db);
        }
    }

    /// Touches the map: a waypoint there goes into the plan, a leg is selected.
    pub(super) fn touch_draft(&mut self, at: Point, suite: &Suite, db: &dyn NavDb) {
        let leg = self.leg_under(at);
        let there = self.waypoints_under(at, suite, db);
        match (&mut self.state.draft, leg) {
            (Some(draft), Some(leg)) if there.is_empty() => {
                draft.offered = None;
                let is_other = draft.changes.leg() != Some(leg);
                draft.changes.take_leg(is_other.then_some(leg));
            }
            _ => self.enter_there(at, suite, db),
        }
    }

    fn waypoints_under(&self, at: Point, suite: &Suite, db: &dyn NavDb) -> Vec<NavPoint> {
        let (Some(map), Some(draft)) = (self.projection, &self.state.draft) else {
            return Vec::new();
        };
        let view = View {
            suite,
            db,
            state: &self.state,
            cache: &self.cache,
            now_s: 0.0,
        };
        let [lat, lon] = map.unproject(at);
        let mut there = waypoints_at(&view, &map, LatLon::new(lat, lon));
        for point in draft.changes.plan().points() {
            let place = map.project(point.at.lat_deg, point.at.lon_deg);
            let near = (place.x - at.x).hypot(place.y - at.y) < REACH_PX;
            if near && !there.iter().any(|known| known.ident == point.ident) {
                there.push(point.clone());
            }
        }
        there
    }

    /// Enters the waypoint at `at`; the pilot says which when there are several, and whether
    /// to make one when there is none.
    fn enter_there(&mut self, at: Point, suite: &Suite, db: &dyn NavDb) {
        let there = self.waypoints_under(at, suite, db);
        let (Some(map), Some(draft)) = (self.projection, &mut self.state.draft) else {
            return;
        };
        draft.offered = None;
        let [lat, lon] = map.unproject(at);
        let place = LatLon::new(lat, lon);
        if there.is_empty() {
            let insert = |point: &NavPoint| Act::Draft(DraftAct::Insert(Box::new(point.clone())));
            let act = storing(&suite.fms, place, db, insert);
            let question = "There is no waypoint here. Create a user waypoint?";
            self.state.open(Popup::asking(question, act));
            return;
        }
        let new = there
            .into_iter()
            .filter(|point| !draft.changes.stands(point));
        let new: Vec<NavPoint> = new.collect();
        match new.as_slice() {
            [] => {}
            [only] => self.draft_insert(only.clone(), db),
            _ => draft.offered = Some((place, new)),
        }
    }
}
