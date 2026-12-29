//! The airways of a plan: the points that each has put there, one behind the other.

use alloc::borrow::ToOwned;
use core::ops::Range;

use crate::navdata::NavDb;
use crate::refusal::Refusal;

use super::{FlightPlan, PlanLeg, PointOrigin};

impl FlightPlan {
    /// The airway along which the leg at `place` leads. A hold of the crew is on that of its
    /// waypoint.
    #[must_use]
    pub fn airway_at(&self, place: usize) -> Option<&str> {
        let leg = self.legs.get(place)?;
        let leg = if leg.is_crew_hold() {
            self.legs.get(place.checked_sub(1)?)?
        } else {
            leg
        };
        match &leg.origin {
            PointOrigin::Airway(route) => Some(route),
            PointOrigin::Pilot | PointOrigin::Procedure(_) => None,
        }
    }

    /// The places of all legs along the airway of the leg at `place`.
    #[must_use]
    pub fn airway_around(&self, place: usize) -> Option<Range<usize>> {
        let route = self.airway_at(place)?;
        let is_on_it = |place: &usize| self.airway_at(*place) == Some(route);
        let before = (0..place).rev().take_while(is_on_it).count();
        let from_here = (place..self.legs.len()).take_while(is_on_it).count();
        Some(place - before..place + from_here)
    }

    /// The place of the waypoint at which the airway is joined whose first leg is at `first`.
    #[must_use]
    pub fn airway_entry(&self, first: usize) -> Option<usize> {
        let mut before = self.legs.iter().enumerate().take(first).rev();
        let (entry, _) = before.find(|(_, leg)| !leg.is_crew_hold())?;
        Some(entry)
    }

    pub(super) fn insert_airway(
        &mut self,
        index: usize,
        (route, exit): (&str, &str),
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let entry = self.legs.get(index).ok_or(Refusal::NoSuchWaypoint)?;
        let along = db.airway(route, entry.ident(), exit);
        if along.is_empty() {
            return Err(Refusal::AirwayNotJoined);
        }
        let legs = along
            .into_iter()
            .skip(1)
            .map(|point| PlanLeg::to(point).put_by(PointOrigin::Airway(route.to_owned())))
            .collect();
        let behind = self.behind_hold(index + 1);
        self.keep_approach_whole(behind)?;
        self.insert(behind, legs);
        Ok(())
    }

    /// Takes the airway out on which the leg at `place` is, and tells where it began.
    pub(super) fn remove_airway(&mut self, place: usize) -> Result<usize, Refusal> {
        let legs = self.airway_around(place).ok_or(Refusal::NoSuchWaypoint)?;
        let first = legs.start;
        self.legs.drain(legs);
        Ok(first)
    }

    /// Puts another airway in the place of the one on which the leg at `place` is, from the same
    /// waypoint on.
    pub(super) fn replace_airway(
        &mut self,
        place: usize,
        way: (&str, &str),
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let first = self.remove_airway(place)?;
        let entry = self.airway_entry(first).ok_or(Refusal::NoSuchWaypoint)?;
        self.insert_airway(entry, way, db)
    }
}
