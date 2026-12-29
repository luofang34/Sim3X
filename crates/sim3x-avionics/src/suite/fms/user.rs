//! The waypoints in memory.

use alloc::collections::BTreeSet;

use crate::navdata::{Ident, NavPoint, PointKind};
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::beside::Beside;

use super::command::UserCommand;
use super::{ActiveLeg, FlightPlan, Fms, Here, Navigation, PlanLeg, PlanRequest};

/// Waypoints the memory holds.
pub const MAX_USER: usize = 3_000;
/// Two places closer than this are one, nautical miles.
pub(super) const SAME_NM: f64 = 0.01;
/// Letters in a waypoint's name.
pub(super) const LONGEST_IDENT: usize = 10;

impl Navigation {
    /// The waypoint `before` of the pilot has become `point`: a leg that ends there leads there.
    fn move_end(&mut self, before: &NavPoint, point: &NavPoint) {
        let ends_there = |leg: &ActiveLeg| is_to(&leg.to, before);
        if let Some(mut leg) = self.leg.clone().filter(ends_there) {
            leg.to.lead_to(point.clone());
            self.go_on_along(leg);
        }
    }

    /// The same, and in its plan too.
    pub(super) fn move_point(&mut self, before: &NavPoint, point: &NavPoint) {
        self.move_end(before, point);
        self.plan.move_point(before, point);
    }
}

impl FlightPlan {
    /// The waypoint `before` of the pilot has become `point`.
    pub(super) fn move_point(&mut self, before: &NavPoint, point: &NavPoint) {
        self.legs
            .iter_mut()
            .filter(|leg| is_to(leg, before))
            .for_each(|leg| leg.lead_to(point.clone()));
    }
}

/// What the waypoint `before` of the crew is now among its waypoints, if that is sure. One without
/// its name that stands alone in its place has a new name.
pub(super) fn what_became_of<'a>(before: &NavPoint, crew: &'a [NavPoint]) -> Option<&'a NavPoint> {
    let named = crew.iter().find(|point| point.ident == before.ident);
    if named.is_some_and(|named| is_it(named, before)) {
        return named;
    }
    let is_there = |point: &&NavPoint| point.at.distance_nm(before.at) < SAME_NM;
    let mut there = crew.iter().filter(is_there);
    match (named, there.next(), there.next()) {
        (Some(moved), None, _) => Some(moved),
        (None, Some(renamed), None) => Some(renamed),
        _ => None,
    }
}

impl Fms {
    pub(super) fn user_command(
        &mut self,
        command: UserCommand,
        here: Here,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        match command {
            UserCommand::Store(point) => {
                let point = named(*point)?;
                self.user_points.retain(|kept| kept.ident != point.ident);
                if self.user_points.len() >= MAX_USER {
                    return Err(Refusal::MemoryFull);
                }
                self.user_points.push(point);
            }
            UserCommand::Change(ident, point) => {
                self.change_user(&ident, named(*point)?, here, beside)?;
            }
            UserCommand::Delete(ident) => {
                self.user(&ident)?;
                self.user_points.retain(|kept| *kept.ident != *ident);
            }
        }
        Ok(())
    }

    fn user(&self, ident: &str) -> Result<usize, Refusal> {
        let place = self.user_points.iter().position(|p| p.ident == ident);
        place.ok_or(Refusal::NoSuchWaypoint)
    }

    /// Changes a waypoint where it is stored, and in every plan. That it is stored so does not
    /// depend on the navigator.
    fn change_user(
        &mut self,
        ident: &str,
        point: NavPoint,
        here: Here,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        let place = self.user(ident)?;
        if point.ident != ident && self.user(&point.ident).is_ok() {
            return Err(PlanRefusal::WaypointExists.into());
        }
        let kept = self.user_points.get_mut(place);
        let kept = kept.ok_or(Refusal::NoSuchWaypoint)?;
        let before = core::mem::replace(kept, point.clone());
        let request = PlanRequest::MovePoint(&before, &point);
        self.navigator.ask(request, here, beside).ok();
        self.own.move_point(&before, &point);
        for plan in &mut self.stored {
            plan.move_point(&before, &point);
        }
        self.recent
            .iter_mut()
            .filter(|recent| is_it(recent, &before))
            .for_each(|recent| *recent = point.clone());
        Ok(())
    }

    /// The first automatic name no stored waypoint has: `USR001`.
    #[must_use]
    pub fn free_name(&self) -> Ident {
        let number = |ident: &str| ident.strip_prefix("USR")?.parse::<usize>().ok();
        let points = self.user_points.iter();
        let taken: BTreeSet<usize> = points.filter_map(|p| number(&p.ident)).collect();
        let free = (1..)
            .zip(taken.range(1..))
            .find(|(free, taken)| free != *taken);
        let next = free.map_or(taken.range(1..).count() + 1, |(free, _)| free);
        // There is room for any number of waypoints the memory holds.
        Ident::written(format_args!("USR{next:03}")).unwrap_or_default()
    }
}

fn is_to(leg: &PlanLeg, own: &NavPoint) -> bool {
    leg.point().is_some_and(|point| is_it(point, own))
}

/// Whether `point` is the waypoint `own` of the pilot. A plan keeps the place of one that is
/// deleted, and another can have its name then.
fn is_it(point: &NavPoint, own: &NavPoint) -> bool {
    point.kind == PointKind::User
        && point.ident == own.ident
        && point.at.distance_nm(own.at) < SAME_NM
}

/// `point` as a stored waypoint, if it has a name.
fn named(point: NavPoint) -> Result<NavPoint, Refusal> {
    let length = point.ident.trim().chars().count();
    if !(1..=LONGEST_IDENT).contains(&length) {
        return Err(Refusal::ValueOutOfRange);
    }
    Ok(NavPoint {
        kind: PointKind::User,
        ..point
    })
}
