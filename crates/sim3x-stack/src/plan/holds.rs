//! The holds that the crew makes at the navigator, in the terms of the display.

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::legs::{Length, Side};
use sim3x_avionics::navdata::{Ident, NavDb, NavPoint, PointKind};
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::suite::fms::{CrewHold, FlightPlan, PlanCommand, PlanLeg};
use sim3x_navigator::{Hand, Hold, HoldAt, HoldLength};

use super::place;
use crate::stations::find;

const DAY_S: f64 = 86_400.0;

/// The waypoint `at` which the crew makes the hold `asked`, and that in the terms of the display, now
/// that the navigator has the time `now_s`.
pub(crate) fn hold_at(
    (at, asked): (HoldAt, Hold),
    plan: &FlightPlan,
    (suite, now_s): (&Suite, Option<f64>),
    db: &dyn NavDb,
) -> Result<(NavPoint, CrewHold), Refusal> {
    let point = match at {
        HoldAt::Point(point) => {
            let leg = plan.legs.get(place(point, plan, suite)?);
            leg.and_then(PlanLeg::ends_at).cloned()
        }
        HoldAt::Direct(waypoint) => find(waypoint, plan, &suite.fms, db),
        HoldAt::PresentPosition => None,
    };
    let point = point.ok_or(Refusal::NoSuchWaypoint)?;
    let hold = crew_hold(asked, point.at, now_s, db)?;
    Ok((point, hold))
}

/// Builds a direct-to-hold command at the aircraft's present position (`P.POS`).
pub(super) fn hold_here(
    hold: Hold,
    (suite, now_s): (&Suite, Option<f64>),
    db: &dyn NavDb,
) -> Result<PlanCommand, Refusal> {
    let here = suite
        .sensed
        .navigator
        .fix
        .as_ref()
        .ok_or(Refusal::NothingMeasured)?
        .at;
    let ident = Ident::new("P.POS").map_err(|_| Refusal::ValueOutOfRange)?;
    let point = NavPoint::new(ident, PointKind::User, here);
    let hold = crew_hold(hold, here, now_s, db)?;
    Ok(PlanCommand::DirectToHold(point.into(), None, hold))
}

/// The hold `asked` at the waypoint that lies `at`, made at `now_s`. One with a reminder is refused
/// while no clock is known, for the crew would wait for it in vain.
pub(super) fn crew_hold(
    asked: Hold,
    at: LatLon,
    now_s: Option<f64>,
    db: &dyn NavDb,
) -> Result<CrewHold, Refusal> {
    let cleared_s = match (asked.cleared_min, now_s) {
        (None, _) => None,
        (Some(minutes), Some(now_s)) => Some(next(f64::from(minutes) * 60.0, now_s)),
        (Some(_), None) => return Err(Refusal::NothingMeasured),
    };
    let to_compass = |north_deg: f64| north_deg - db.variation_deg(at);
    Ok(CrewHold {
        inbound_deg: asked.inbound.get() + asked.north_deg.map_or(0.0, to_compass),
        turn: side(asked.turn),
        length: match asked.length {
            HoldLength::Time(length) => Length::Time(length.get()),
            HoldLength::Distance(length) => Length::Distance(length.get()),
        },
        cleared_s,
    })
}

pub(super) const fn side(hand: Hand) -> Side {
    match hand {
        Hand::Left => Side::Left,
        Hand::Right => Side::Right,
    }
}

/// When it is `day_s` seconds after midnight again.
fn next(day_s: f64, now_s: f64) -> f64 {
    let ahead_s = (day_s - now_s) % DAY_S;
    let is_past = ahead_s < 0.0;
    now_s + ahead_s + if is_past { DAY_S } else { 0.0 }
}
