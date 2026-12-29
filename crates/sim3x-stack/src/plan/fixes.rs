//! What the points of an approach in a plan are for.

use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::suite::fms::{FlightPlan, PlanLeg, leg_role};
use sim3x_navigator::ApproachFix;

/// What the point is for to which the leg at `place` leads. A hold there can have it in its place:
/// the missed approach ends in one, and the final approach can begin with one.
pub(super) fn fix_at(plan: &FlightPlan, place: usize) -> Option<ApproachFix> {
    own(plan, place).or_else(|| {
        let next = place.saturating_add(1);
        let holds = held_from(plan, next) == Some(place);
        holds.then(|| own(plan, next)).flatten()
    })
}

/// The same for the row of that leg. That of a hold leaves it to the row of its point, if that is
/// the one before it (fig. 6-20).
pub(super) fn fix_in_row(plan: &FlightPlan, place: usize) -> Option<ApproachFix> {
    let fix = fix_at(plan, place)?;
    let before = held_from(plan, place).and_then(|point| fix_at(plan, point));
    (before != Some(fix)).then_some(fix)
}

/// The place of the leg that leads to the point round which the one at `place` holds, if that is
/// the one before it.
fn held_from(plan: &FlightPlan, place: usize) -> Option<usize> {
    let before = place.checked_sub(1)?;
    let hold = plan.legs.get(place).filter(|leg| leg.is_hold())?;
    let point = plan.legs.get(before).filter(|leg| !leg.is_hold())?;
    let fix = |leg: &PlanLeg| leg.ends_at().map(|point| (point.ident, point.at));
    (fix(hold).is_some() && fix(hold) == fix(point)).then_some(before)
}

fn own(plan: &FlightPlan, place: usize) -> Option<ApproachFix> {
    let leg = plan.legs.get(place)?;
    leg.ends_at()?;
    let next = plan.legs.get(place.saturating_add(1)).map(PlanLeg::leg);
    match leg_role(leg.leg(), next) {
        FixRole::Initial => Some(ApproachFix::Initial),
        FixRole::Final => Some(ApproachFix::Final),
        FixRole::MissedApproachPoint => Some(ApproachFix::MissedPoint),
        FixRole::MissedHold => Some(ApproachFix::MissedHold),
        FixRole::Missed | FixRole::Enroute => None,
    }
}
