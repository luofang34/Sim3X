//! A plan that the crew changes on a map, until the changes are done to the one it was taken from.

mod tried;

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::earth::LatLon;
use crate::navdata::{NavDb, NavPoint};
use crate::refusal::Refusal;

use super::{FlightPlan, LegKind, Navigation, PlanEdit, PlanLeg};

pub use tried::NavigationDraft;

/// A plan with the changes that the crew has made to it on a map so far.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanDraft {
    plan: FlightPlan,
    edits: Vec<PlanEdit>,
    leg: Option<usize>,
}

impl PlanDraft {
    /// `plan` before the first change.
    #[must_use]
    pub const fn of(plan: FlightPlan) -> Self {
        Self {
            plan,
            edits: Vec::new(),
            leg: None,
        }
    }

    /// The plan with its changes.
    #[must_use]
    pub const fn plan(&self) -> &FlightPlan {
        &self.plan
    }

    /// The changes in their order.
    #[must_use]
    pub fn edits(&self) -> &[PlanEdit] {
        &self.edits
    }

    /// The leg into which waypoints go, by the point at which it ends. Without one they go to the
    /// end of the plan.
    #[must_use]
    pub const fn leg(&self) -> Option<usize> {
        self.leg
    }

    /// From now on waypoints go into that `leg`.
    pub const fn take_leg(&mut self, leg: Option<usize>) {
        self.leg = leg;
    }

    /// Where the next waypoint goes.
    fn place(&self) -> usize {
        self.leg.unwrap_or(self.plan.legs.len())
    }

    /// Whether `point` stands already where the next waypoint goes.
    #[must_use]
    pub fn stands(&self, point: &NavPoint) -> bool {
        self.plan.stands_at(self.place(), point)
    }

    /// Puts `point` where the next waypoint goes.
    ///
    /// # Errors
    ///
    /// Returns why that cannot be; then nothing has changed.
    pub fn insert(&mut self, point: NavPoint, db: &dyn NavDb) -> Result<(), Refusal> {
        let edit = PlanEdit::Insert(self.place(), Box::new(point));
        let mut plan = self.plan.clone();
        plan.edit(edit.clone(), db)?;
        self.plan = plan;
        self.edits.push(edit);
        // What comes next goes between the new waypoint and the end of the old leg.
        self.leg = self.leg.map(|leg| leg.saturating_add(1));
        Ok(())
    }
}

impl Navigation {
    /// The same of a plan that is flown: the leg to a waypoint of it that is flown direct begins
    /// where the crew chose that, and not at the waypoint before.
    #[must_use]
    pub fn leg_near(&self, apart: impl Fn(LatLon, LatLon) -> Option<f64>) -> Option<usize> {
        let direct = self.leg.as_ref().and_then(|leg| match leg.kind {
            LegKind::DirectToPlan(index) => Some((index, [leg.from?, leg.to.place()?])),
            _ => None,
        });
        let others = self.plan.spans();
        let others = others.filter(|(index, _)| direct.is_none_or(|(goal, _)| goal != *index));
        nearest(others.chain(direct), apart)
    }
}

/// The nearest of those `legs`.
fn nearest(
    legs: impl Iterator<Item = (usize, [LatLon; 2])>,
    apart: impl Fn(LatLon, LatLon) -> Option<f64>,
) -> Option<usize> {
    legs.filter_map(|(index, [from, to])| Some((index, apart(from, to)?)))
        .min_by(|(_, one), (_, other)| one.total_cmp(other))
        .map(|(index, _)| index)
}

impl FlightPlan {
    /// The leg that is nearest to a place on a map, by the point at which it ends. How far away the
    /// line between two ends is, `apart` says, and nothing of one that is too far away.
    #[must_use]
    pub fn leg_near(&self, apart: impl Fn(LatLon, LatLon) -> Option<f64>) -> Option<usize> {
        nearest(self.spans(), apart)
    }

    /// The straight lines between its waypoints, each by the leg that ends there.
    fn spans(&self) -> impl Iterator<Item = (usize, [LatLon; 2])> {
        let ends = self.legs.iter().map(PlanLeg::place);
        let legs = (1..).zip(ends.clone().zip(ends.skip(1)));
        legs.filter_map(|(index, (from, to))| Some((index, [from?, to?])))
    }

    /// Whether `point` is one of the two between which a waypoint goes that is put in at `index`.
    #[must_use]
    pub fn stands_at(&self, index: usize, point: &NavPoint) -> bool {
        let beside = [index.checked_sub(1), Some(index)];
        let mut beside = beside.into_iter().flatten();
        beside.any(|index| {
            let planned = self.legs.get(index).and_then(PlanLeg::point);
            planned.is_some_and(|planned| planned.ident == point.ident && planned.at == point.at)
        })
    }
}
