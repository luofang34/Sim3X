//! Waypoints at a distance along the plan from another: navigator's guide, "Along Track Offsets".
//! Each is a waypoint of its own from then on, whatever becomes of the other.

use alloc::borrow::ToOwned;
use alloc::{format, vec};

use crate::navdata::{Ident, NavDb, NavPoint, PlaceName, PointKind, place_name};
use crate::refusal::Refusal;

use super::command::Here;
use super::{FlightPlan, LegKind, Navigation, PlanLeg, PointOrigin, Sequence};

/// How far from the other waypoint one can lie, nautical miles.
const REACH_NM: core::ops::RangeInclusive<u16> = 1..=200;

impl PlanLeg {
    /// It leads to a waypoint that was put along the plan. Only of these does the name say the
    /// same as the identifier.
    #[must_use]
    pub fn is_along_track(&self) -> bool {
        let says_both = |point: &NavPoint| {
            let sign = point.ident.rfind(['+', '-'])?;
            let (of, nm) = point.ident.split_at_checked(sign)?;
            Some(point.name == name(of, nm.parse().ok()?))
        };
        self.ends_at().and_then(says_both).unwrap_or(false)
    }
}

/// What a waypoint `nm` nautical miles behind the one called `of`, or before it, is called in the
/// plan (190-01004-03 Rev. P, fig. 4-15).
fn name(of: &str, nm: i16) -> PlaceName {
    let side = if nm < 0 { "Before" } else { "After" };
    place_name(&format!("{}.0 NM {side} {of}", nm.unsigned_abs()))
}

impl FlightPlan {
    /// Puts a waypoint `nm` nautical miles behind the one at which the leg `index` ends, or before
    /// it where that is negative, and tells its place. It lies on the leg that leads there: that
    /// one farther away is refused is assumed.
    pub(super) fn add_along(&mut self, index: usize, nm: i16) -> Result<usize, Refusal> {
        let out_nm = f64::from(nm.unsigned_abs());
        let leg = self.legs.get(index).filter(|leg| !leg.is_hold());
        let of = leg.and_then(PlanLeg::ends_at).map(|point| point.ident);
        let of = of.ok_or(Refusal::NoSuchWaypoint)?;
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
        let ident = Ident::written(format_args!("{of}{nm:+}"));
        let ident = ident.map_err(|_| Refusal::ValueOutOfRange)?;
        let mut point = NavPoint::new(ident, PointKind::User, at);
        point.name = name(&of, nm);
        let leg = PlanLeg::to(point);
        // It parts a way along an airway without leaving it.
        let airway = self.airway_at(place).map(ToOwned::to_owned);
        self.insert(
            place,
            vec![match airway {
                Some(airway) => leg.put_by(PointOrigin::Airway(airway)),
                None => leg,
            }],
        );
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
