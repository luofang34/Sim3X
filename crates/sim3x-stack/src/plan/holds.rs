//! The holds that the crew makes at the navigator, in the terms of the display.

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::legs::{Length, Side};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::suite::fms::CrewHold;
use sim3x_navigator::{Hand, Hold, HoldLength};

const DAY_S: f64 = 86_400.0;

/// The hold `asked` at the waypoint that lies `at`. One with a reminder is refused while no clock
/// is known, for the crew would wait for it in vain.
pub(super) fn crew_hold(
    asked: Hold,
    at: LatLon,
    suite: &Suite,
    db: &dyn NavDb,
) -> Result<CrewHold, Refusal> {
    let cleared_s = match (asked.cleared_min, suite.sensed.utc_s) {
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
