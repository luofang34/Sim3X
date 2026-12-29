//! What the legs of a plan and of a procedure are called.

use sim3x_avionics::Suite;
use sim3x_avionics::legs::{Leg, Path};
use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::suite::fms;

/// The name of a leg, with its courses magnetic where the aircraft is.
pub(crate) fn leg_name(suite: &Suite, leg: &Leg) -> String {
    fms::leg_name(leg, suite.flight.variation_deg)
}

/// What the fix of `leg` is for in its approach, and what is flown at it where that is more
/// than to go there. `next` is the leg behind it.
pub(crate) fn leg_part(leg: &Leg, next: Option<&Leg>) -> String {
    let role = match leg.role {
        FixRole::Initial => "IA",
        FixRole::Final => "FA",
        FixRole::MissedApproachPoint => "MA",
        FixRole::MissedHold => "MH",
        // Data that do not tell the hold: the missed approach leads to it with its last leg.
        FixRole::Missed if next.is_none_or(|next| !next.role.is_missed()) => "MH",
        FixRole::Missed | FixRole::Enroute => "",
    };
    let flown = match leg.path() {
        Path::Hold { .. } => "Hold",
        Path::Reversal { .. } => "Proc Turn",
        _ => "",
    };
    let words = [role, flown].into_iter().filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// Whether a leg is flown on a heading, along no line over the ground.
pub(crate) const fn is_heading(leg: &Leg) -> bool {
    matches!(leg.path(), Path::Heading { .. })
}

#[cfg(test)]
mod tests {
    use sim3x_avionics::demo::point;
    use sim3x_avionics::navdata::{PointKind, ProcedureLeg};

    use super::*;

    #[test]
    fn one_leg_of_a_missed_approach_is_named_as_its_hold() {
        let parts = |roles: &[FixRole]| {
            let place = || point("MISSD", PointKind::Fix, 90.0, 8.0);
            let legs = roles.iter().map(|role| ProcedureLeg::to(place(), *role));
            let legs: Vec<_> = legs.map(|to| to.leg).collect();
            let part = |(index, leg)| leg_part(leg, legs.get(index + 1));
            legs.iter().enumerate().map(part).collect::<Vec<_>>()
        };
        let (point, missed) = (FixRole::MissedApproachPoint, FixRole::Missed);
        let hold = FixRole::MissedHold;
        assert_eq!(parts(&[point, missed, missed]), ["MA", "", "MH"]);
        assert_eq!(parts(&[point, missed, hold]), ["MA", "", "MH"]);
        assert_eq!(parts(&[point, hold]), ["MA", "MH"]);
    }
}
