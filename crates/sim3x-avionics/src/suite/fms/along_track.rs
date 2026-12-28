//! Waypoints at a distance along the plan from another: navigator's guide, "Along Track Offsets".
//! Each is a waypoint of its own from then on, whatever becomes of the other.

use alloc::vec;

use crate::navdata::{Ident, NavDb, NavPoint, PointKind};
use crate::refusal::Refusal;

use super::command::Here;
use super::{FlightPlan, LegKind, Navigation, PlanLeg, Sequence};

/// How far from the other waypoint one can lie, nautical miles.
const REACH_NM: core::ops::RangeInclusive<u16> = 1..=200;

impl FlightPlan {
    /// Puts a waypoint `nm` nautical miles behind the one at which the leg `index` ends, or before
    /// it where that is negative, and tells its place. It lies on the leg that leads there: that
    /// one farther away is refused is assumed.
    fn add_along(&mut self, index: usize, nm: i16) -> Result<usize, Refusal> {
        let out_nm = f64::from(nm.unsigned_abs());
        let leg = self.legs.get(index).filter(|leg| !leg.is_hold());
        let ident = leg.and_then(PlanLeg::ends_at).map(|point| point.ident);
        let ident = ident.ok_or(Refusal::NoSuchWaypoint)?;
        let place = if nm < 0 {
            index
        } else {
            self.behind_hold(index + 1)
        };
        let [from, to] = self.line_of(place).ok_or(Refusal::NoSuchWaypoint)?;
        let is_near = REACH_NM.contains(&nm.unsigned_abs());
        if !is_near || out_nm >= from.distance_nm(to) {
            return Err(Refusal::ValueOutOfRange);
        }
        let at = if nm < 0 {
            to.moved(to.course_deg(from), out_nm)
        } else {
            from.moved(from.course_deg(to), out_nm)
        };
        let ident = Ident::written(format_args!("{ident}{nm:+}"));
        let ident = ident.map_err(|_| Refusal::ValueOutOfRange)?;
        let point = NavPoint::new(ident, PointKind::User, at);
        self.insert(place, vec![PlanLeg::to(point)]);
        Ok(place)
    }
}

impl Navigation {
    /// Puts a waypoint `nm` nautical miles behind that at which the plan's leg `index` ends, or
    /// before it. One that lies ahead on the leg being flown is flown to first.
    pub(super) fn add_along(
        &mut self,
        (index, nm): (usize, i16),
        here: Here,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let active = self.leg.as_ref().map(|leg| leg.kind);
        let mut added = None;
        self.change(here, db, |plan| {
            added = Some(plan.add_along(index, nm)?);
            plan.checked()
        })?;
        let Some(place) = added.filter(|place| active == Some(LegKind::Plan(*place))) else {
            return Ok(());
        };
        let line = self.plan.line_of(place).zip(here.at);
        let is_ahead = line.is_some_and(|([from, to], here)| {
            here.about(from, from.course_deg(to)).along_nm < from.distance_nm(to)
        });
        if is_ahead && self.sequence == Sequence::Running {
            self.follow_edit(place);
        }
        Ok(())
    }
}
