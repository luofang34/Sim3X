//! The waypoint at which the descent ends that the crew plans at the navigator
//! (190-01004-03 Rev. P, sec. 14.1).

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::NavPoint;
use sim3x_avionics::suite::fms::{LegKind, ListedLeg, Navigation, PlanLeg};
use sim3x_lines::Height;
use sim3x_navigator::{DescentTarget, PlanPoint};

use super::{goal, ident_at};
use crate::stations::waypoint;

/// The `chosen` one of the plan that is `flown`, or its last one, and how far it is. `figures` are
/// those of the legs. A plan can have several points of one name: the one that is nearest to the
/// place of the chosen one is it, for legs before it may have come and gone.
pub(super) fn target(
    chosen: Option<PlanPoint>,
    flown: &Navigation,
    figures: &[ListedLeg],
    suite: &Suite,
) -> Option<DescentTarget> {
    let told = |point: &NavPoint, is_last, ahead_nm| {
        let elevation = point.elevation_ft.and_then(|ft| Height::new(ft).ok());
        Some(DescentTarget {
            waypoint: waypoint(point)?,
            elevation,
            is_last,
            ahead_nm,
            is_final: flown.on_vectors() || flown.is_behind_final_fix(),
        })
    };
    let ahead_nm = flown.guidance.and_then(|guidance| guidance.ahead_nm);
    let leg = flown.leg.as_ref()?;
    if leg.kind == LegKind::DirectTo {
        return told(leg.to.point()?, true, ahead_nm);
    }
    let active = flown.active_index()?;
    let legs = flown.plan.legs.iter().enumerate();
    let places = legs
        .filter(|(_, leg)| goal(leg).is_some())
        .map(|(at, _)| at);
    let last = places.clone().next_back()?;
    let is_it = |place: &usize| {
        let ident = ident_at(&flown.plan, *place, suite);
        chosen.is_some_and(|chosen| ident == Some(chosen.ident))
    };
    let far = |place: &usize| chosen.map(|chosen| place.abs_diff(chosen.place));
    let place = places.filter(is_it).min_by_key(far).unwrap_or(last);
    let point = flown.plan.legs.get(place).and_then(PlanLeg::ends_at)?;
    let ahead_nm = if place < active {
        // The legs since then lie behind the aircraft, but for the rest of the one that it flies.
        let since = flown.plan.listed().into_iter().skip(place + 1);
        let since = since.take(active - place).map(|leg| leg.nm);
        let since_nm: Option<f64> = since.sum();
        ahead_nm.zip(since_nm).map(|(ahead, since)| ahead - since)
    } else {
        figures.get(place).and_then(|figures| figures.total_nm)
    };
    told(point, place == last, ahead_nm)
}
