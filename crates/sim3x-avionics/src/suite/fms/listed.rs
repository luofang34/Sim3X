//! What stands in a list of a plan, whichever screen shows it.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::legs::{End, Leg, Path};
use crate::navdata::FixRole;
use crate::suite::selections::compass;

use super::strokes::plate;
use super::{FlightPlan, Navigation, PlanLeg};

/// The figures of one leg in a list.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ListedLeg {
    /// Its true course, degrees.
    pub course_deg: Option<f64>,
    /// Its length, nautical miles.
    pub nm: Option<f64>,
    /// How far it is to its end from where the list counts, nautical miles.
    pub total_nm: Option<f64>,
}

impl FlightPlan {
    /// The figures of every leg of a plan that nobody flies.
    #[must_use]
    pub fn listed(&self) -> Vec<ListedLeg> {
        self.listed_as(None, None, &[])
    }

    /// The figures of every leg: a flown one has none, the active one counts from the aircraft,
    /// to which the course and the distance of `guided` belong, and without one all count from
    /// the start of the plan. One that is `unflown` has none, and behind it nobody knows how far
    /// it is.
    fn listed_as(
        &self,
        active: Option<usize>,
        guided: Option<(f64, Option<f64>)>,
        unflown: &[usize],
    ) -> Vec<ListedLeg> {
        let mut total = Some(0.0);
        let figures = self.figures().into_iter().enumerate();
        figures
            .map(|(index, lies)| {
                let is_past = active.is_some_and(|active| index < active);
                if is_past || unflown.contains(&index) {
                    total = total.filter(|_| is_past);
                    return ListedLeg::default();
                }
                let flown = guided.filter(|_| active == Some(index));
                let nm = flown.map_or(lies.nm, |(_, nm)| nm);
                total = total.map(|total| total + nm.unwrap_or(0.0));
                ListedLeg {
                    course_deg: flown.map(|(course, _)| course).or(lies.course_deg),
                    nm,
                    total_nm: nm.and(total),
                }
            })
            .collect()
    }
}

impl Navigation {
    /// The figures of every leg of the plan as it is flown. Those at the places `unflown` have
    /// none.
    #[must_use]
    pub fn listed(&self, unflown: &[usize]) -> Vec<ListedLeg> {
        let guided = self.guidance.map(|g| (g.shown_deg, g.distance_nm));
        self.plan.listed_as(self.active_index(), guided, unflown)
    }
}

/// What the fix of `leg` is for in its approach. `next` is the leg behind it.
#[must_use]
pub fn leg_role(leg: &Leg, next: Option<&Leg>) -> FixRole {
    match leg.role {
        // Data that do not tell the hold: the missed approach leads to it with its last leg.
        FixRole::Missed if next.is_none_or(|next| !next.role.is_missed()) => FixRole::MissedHold,
        role => role,
    }
}

/// The name of a leg: that of its fix, or where it ends at none, what is flown until it ends.
/// Magnetic north is `variation_deg` east of true north.
#[must_use]
pub fn leg_name(leg: &Leg, variation_deg: f64) -> String {
    match leg.path() {
        Path::Heading { deg } => format!("HDG {}°", magnetic(*deg, variation_deg)),
        _ => end(leg, variation_deg),
    }
}

/// What ends the leg `planned`, where the list tells its heading or its course beside it: its fix,
/// an altitude, a distance or a radial, and what the plate on the map says where only the crew
/// ends it. One that ends with the turn onto the next leg is called by what is flown. `next` is
/// the leg behind it.
#[must_use]
pub fn leg_end(planned: &PlanLeg, next: Option<&PlanLeg>, variation_deg: f64) -> String {
    match plate(planned, next) {
        Some(words) => words.to_owned(),
        None => end(planned.leg(), variation_deg),
    }
}

fn magnetic(true_deg: f64, variation_deg: f64) -> String {
    format!("{:03.0}", compass(true_deg - variation_deg))
}

fn end(leg: &Leg, variation_deg: f64) -> String {
    let magnetic = |true_deg: f64| magnetic(true_deg, variation_deg);
    match (leg.path(), leg.end()) {
        (Path::Hold { .. } | Path::Reversal { .. }, _) | (_, End::Fix) => {
            leg.fix().map_or("", |fix| &fix.ident).to_owned()
        }
        (_, End::Altitude(ft)) => format!("{ft:.0}FT"),
        (_, End::Distance { nm, .. }) => format!("D{nm:.1}"),
        (_, End::Radial { deg, .. }) => format!("R-{}", magnetic(*deg)),
        (_, End::Length(nm)) => format!("{nm:.1}NM"),
        (Path::Heading { deg }, End::NextLeg) => format!("HDG {}°", magnetic(*deg)),
        (Path::Course { deg, .. }, End::NextLeg) => format!("CRS {}°", magnetic(*deg)),
        (_, End::Crew | End::NextLeg) => "MANSEQ".to_owned(),
    }
}
