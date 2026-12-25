//! What the legs of a plan and of a procedure are called.

use sim3x_avionics::Suite;
use sim3x_avionics::legs::{End, Leg, Path};
use sim3x_avionics::navdata::FixRole;

use super::fields::to_magnetic;
use super::style::compass;

/// The name of a leg: that of its fix, or where it ends at none, what is flown until it ends.
pub(crate) fn leg_name(suite: &Suite, leg: &Leg) -> String {
    let magnetic = |deg: f64| compass(to_magnetic(suite, deg));
    match (leg.path(), leg.end()) {
        (Path::Heading { deg }, _) => format!("HDG {}°", magnetic(*deg)),
        (Path::Hold { .. } | Path::Reversal { .. }, _) | (_, End::Fix) => {
            leg.fix().map_or("", |fix| &fix.ident).to_owned()
        }
        (_, End::Altitude(ft)) => format!("{ft:.0}FT"),
        (_, End::Distance { nm, .. }) => format!("D{nm:.1}"),
        (_, End::Radial { deg, .. }) => format!("R-{}", magnetic(*deg)),
        (_, End::Length(nm)) => format!("{nm:.1}NM"),
        (Path::Course { deg, .. }, End::NextLeg) => format!("CRS {}°", magnetic(*deg)),
        (_, End::Crew | End::NextLeg) => "MANSEQ".to_owned(),
    }
}

/// What the fix of `leg` is for in its approach, and what is flown at it where that is more
/// than to go there. `next` is the leg behind it.
pub(crate) fn leg_part(leg: &Leg, next: Option<&Leg>) -> String {
    let role = match leg.role {
        FixRole::Initial => "IA",
        FixRole::Final => "FA",
        FixRole::MissedApproachPoint => "MA",
        // The missed approach leads to a hold, at the fix of its last leg.
        FixRole::Missed if next.is_none_or(|next| next.role != FixRole::Missed) => "MH",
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
