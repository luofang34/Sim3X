//! Departures, arrivals and approaches, from the compiled FAA procedure pack.

mod legs;
mod levels;
mod limits;
mod steps;
#[cfg(test)]
mod tests;
mod title;

use flightdeck_map::cifp::{
    CifpDatabase, CifpLegSummary, CifpProcedureSummary, CifpTransitionSummary,
};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{
    ApproachGuidance, PathPoint, ProcedureHead, ProcedureKind, PublishedRoute, SatelliteChannel,
};

use crate::error::NavDataError;

pub use legs::LegProblem;
pub(crate) use legs::{PublishedLeg, PublishedLegs};
pub(crate) use levels::{ServiceLevels, columns};
pub(crate) use steps::Step;

/// The pack's codes for what a stretch of a procedure is.
const RUNWAY_PHASE: u8 = 0;
const COMMON_PHASE: u8 = 1;
const ENROUTE_PHASE: u8 = 2;

/// The procedures of a pack.
#[derive(Debug, Clone)]
pub(crate) struct Procedures {
    pack: CifpDatabase,
    levels: Option<ServiceLevels>,
    published: Option<PublishedLegs>,
}

/// A procedure as the avionics load it.
///
/// A departure or an arrival has two ends to choose, and the avionics choose one, so each
/// different way at the runway end is a procedure of its own.
struct Variant<'a> {
    key: String,
    /// The runway transitions on which all is flown alike.
    runways: Vec<&'a CifpTransitionSummary>,
}

/// What comes into a flight plan of a procedure.
#[derive(Debug, PartialEq)]
enum Flown {
    /// Its legs, where the text file has them.
    Legs(Vec<PublishedLeg>),
    /// Its fixes in a row.
    Fixes(Vec<Step>),
}

impl Procedures {
    /// The procedures of `pack`, with the service levels of its approaches and the published
    /// legs of all of them if known.
    pub(crate) const fn new(
        pack: CifpDatabase,
        levels: Option<ServiceLevels>,
        published: Option<PublishedLegs>,
    ) -> Self {
        Self {
            pack,
            levels,
            published,
        }
    }

    /// The procedures of the airport `ident`: departures, arrivals, then approaches, each
    /// by title.
    pub(crate) fn heads(&self, ident: &str) -> Vec<ProcedureHead> {
        let summaries = self.of_airport(ident);
        let mut heads: Vec<ProcedureHead> = summaries
            .iter()
            .flat_map(|summary| {
                let variants = self.variants(summary);
                variants
                    .into_iter()
                    .filter(|variant| self.has_fixes(summary, variant.runways.first().copied()))
                    .map(|variant| self.head(summary, variant))
            })
            .collect();
        heads.sort_by(|a, b| (a.kind as u8, &a.title).cmp(&(b.kind as u8, &b.title)));
        heads
    }

    /// The departures, then the arrivals of the airport `ident`, each by name. Every runway that
    /// one is published for is in it, though all can be flown alike on two of them.
    pub(crate) fn routes(&self, ident: &str) -> Vec<PublishedRoute> {
        let summaries = self.of_airport(ident);
        let is_route = |summary: &&CifpProcedureSummary| kind(summary) != ProcedureKind::Approach;
        let routes = summaries.iter().filter(is_route);
        let mut routes: Vec<PublishedRoute> = routes
            .filter_map(|summary| {
                let own: Vec<_> = of_runways(summary).collect();
                let flown = own.iter().copied();
                let flown: Vec<_> = flown
                    .filter(|runway| self.has_fixes(summary, Some(runway)))
                    .collect();
                let is_flown =
                    !flown.is_empty() || (own.is_empty() && self.has_fixes(summary, None));
                let mut runways: Vec<_> = flown.iter().map(|branch| branch.ident.clone()).collect();
                runways.sort_unstable();
                is_flown.then(|| PublishedRoute {
                    ident: summary.procedure_ident.clone(),
                    kind: kind(summary),
                    runways,
                    transitions: transitions(summary),
                })
            })
            .collect();
        routes.sort_by(|a, b| (a.kind as u8, &a.ident).cmp(&(b.kind as u8, &b.ident)));
        routes
    }

    /// The procedure `key` of the airport `ident`: one of its [heads](Self::heads), or a route
    /// for one runway.
    pub(crate) fn head_of(&self, ident: &str, key: &str) -> Option<ProcedureHead> {
        let summaries = self.of_airport(ident);
        let (summary, runway) = self.way(&summaries, key)?;
        let listed = self.variants(summary).into_iter().find(|v| v.key == key);
        let own = || Variant {
            key: key.to_owned(),
            runways: runway.into_iter().collect(),
        };
        Some(self.head(summary, listed.unwrap_or_else(own)))
    }

    /// The procedure `key` among `summaries`, and the runway that it is flown from or to.
    fn way<'a>(
        &self,
        summaries: &'a [CifpProcedureSummary],
        key: &str,
    ) -> Option<(&'a CifpProcedureSummary, Option<&'a CifpTransitionSummary>)> {
        let (ident, runway) = PublishedRoute::parts(key);
        let mut of_name = summaries.iter().filter(|it| it.procedure_ident == ident);
        of_name.find_map(|summary| {
            let of_key = |variant: &Variant<'_>| variant.key == key;
            if let Some(listed) = self.variants(summary).into_iter().find(of_key) {
                return Some((summary, listed.runways.first().copied()));
            }
            let runway =
                of_runways(summary).find(|branch| Some(branch.ident.as_str()) == runway)?;
            Some((summary, Some(runway)))
        })
    }

    /// Whether the airport `ident` has an instrument approach.
    pub(crate) fn has_approach(&self, ident: &str) -> bool {
        let mut summaries = self.of_airport(ident).into_iter();
        summaries.any(|summary| kind(&summary) == ProcedureKind::Approach)
    }

    /// The steps of the procedure `key` of the airport `ident` from `transition`; none if
    /// there is no such procedure or transition.
    pub(crate) fn steps(&self, ident: &str, key: &str, transition: Option<&str>) -> Vec<Step> {
        let summaries = self.of_airport(ident);
        let Some((summary, runway)) = self.way(&summaries, key) else {
            return Vec::new();
        };
        let chosen = match transition {
            None => Vec::new(),
            Some(name) => match enroute(summary).find(|branch| branch.ident == name) {
                Some(branch) => self.legs(branch),
                None => return Vec::new(),
            },
        };
        self.steps_of(summary, runway, &chosen)
    }

    /// The steps of the way through `summary` that `chosen` leads into or out of.
    fn steps_of(
        &self,
        summary: &CifpProcedureSummary,
        runway: Option<&CifpTransitionSummary>,
        chosen: &[CifpLegSummary],
    ) -> Vec<Step> {
        let common: Vec<_> = summary
            .transitions
            .iter()
            .filter(|branch| branch.phase == COMMON_PHASE)
            .flat_map(|branch| self.legs(branch))
            .collect();
        let runway = runway.map(|branch| self.legs(branch)).unwrap_or_default();
        match kind(summary) {
            ProcedureKind::Approach => steps::approach(&common, chosen),
            ProcedureKind::Departure => steps::route([&runway, &common, chosen]),
            ProcedureKind::Arrival => steps::route([chosen, &common, &runway]),
        }
    }

    /// Where the antenna of the localizer `ident` nearest to `near` stands, if the text file
    /// has one.
    pub(crate) fn localizer(&self, ident: &str, near: LatLon) -> Option<LatLon> {
        let antennas = self.published.as_ref()?.localizers(ident).iter().copied();
        antennas.min_by(|a, b| a.distance_nm(near).total_cmp(&b.distance_nm(near)))
    }

    /// The published legs of the procedure `key` of the airport `ident` from `transition`;
    /// none if there is no such procedure or transition, or if they are not known.
    pub(crate) fn published_legs(
        &self,
        ident: &str,
        key: &str,
        transition: Option<&str>,
    ) -> Result<Vec<PublishedLeg>, NavDataError> {
        let summaries = self.of_airport(ident);
        let found = self.way(&summaries, key);
        let (Some(published), Some((summary, runway))) = (&self.published, found) else {
            return Ok(Vec::new());
        };
        if transition.is_some_and(|name| enroute(summary).all(|branch| branch.ident != name)) {
            return Ok(Vec::new());
        }
        let route = legs::Route {
            runway: runway.map(|branch| branch.ident.as_str()),
            transition,
        };
        published.of(ident, kind(summary), &summary.procedure_ident, route)
    }

    /// The path point of the approach `key` of the airport `ident`, if the text file has one.
    pub(crate) fn path_point(&self, ident: &str, key: &str) -> Option<PathPoint> {
        self.published.as_ref()?.path_point(ident, key)
    }

    /// The channel of the approach `key` of the airport `ident`, if the text file has one.
    pub(crate) fn satellite_channel(&self, ident: &str, key: &str) -> Option<SatelliteChannel> {
        self.published.as_ref()?.satellite_channel(ident, key)
    }

    /// What the pack has for an airport. The published data has an approach with ways in but
    /// no final segment, which leads to no runway and is left out.
    fn of_airport(&self, ident: &str) -> Vec<CifpProcedureSummary> {
        let mut summaries = self.pack.procedures_for_airport(ident, None);
        summaries.retain(|summary| {
            let mut branches = summary.transitions.iter();
            kind(summary) != ProcedureKind::Approach || branches.any(|b| b.phase == COMMON_PHASE)
        });
        summaries
    }

    /// Whether any way through a procedure from or to that runway comes to a fix. A departure can
    /// be headings and radar vectors from end to end, which leaves a flight plan nothing to load.
    fn has_fixes(
        &self,
        summary: &CifpProcedureSummary,
        runway: Option<&CifpTransitionSummary>,
    ) -> bool {
        let own = runway.into_iter();
        let shared = summary.transitions.iter();
        own.chain(shared.filter(|branch| branch.phase != RUNWAY_PHASE))
            .any(|branch| self.legs(branch).iter().any(|leg| leg.has_coordinates))
    }

    fn legs(&self, branch: &CifpTransitionSummary) -> Vec<CifpLegSummary> {
        self.pack
            .legs_for_transition(branch.first_leg_index, branch.leg_count)
    }

    /// What is flown from or to `runway`, whatever way leads out or in at the other end. A leg
    /// that cannot be read leaves the fixes, as it does when the procedure is loaded.
    fn flown(&self, summary: &CifpProcedureSummary, runway: &CifpTransitionSummary) -> Flown {
        let route = legs::Route {
            runway: Some(&runway.ident),
            transition: None,
        };
        let (airport, ident) = (&summary.airport_ident, &summary.procedure_ident);
        let published = self.published.as_ref();
        let legs = published.and_then(|legs| legs.of(airport, kind(summary), ident, route).ok());
        match legs.filter(|legs| !legs.is_empty()) {
            Some(legs) => Flown::Legs(legs),
            None => Flown::Fixes(self.steps_of(summary, Some(runway), &[])),
        }
    }

    fn variants<'a>(&self, summary: &'a CifpProcedureSummary) -> Vec<Variant<'a>> {
        let mut ways: Vec<(Flown, Vec<&CifpTransitionSummary>)> = Vec::new();
        for branch in of_runways(summary) {
            let flown = self.flown(summary, branch);
            match ways.iter_mut().find(|(known, _)| *known == flown) {
                Some((_, runways)) => runways.push(branch),
                None => ways.push((flown, vec![branch])),
            }
        }
        let ident = &summary.procedure_ident;
        if ways.len() < 2 {
            return vec![Variant {
                key: ident.clone(),
                runways: ways.pop().map(|(_, runways)| runways).unwrap_or_default(),
            }];
        }
        ways.into_iter()
            .map(|(_, runways)| Variant {
                key: PublishedRoute::key(ident, runways.first().map(|first| first.ident.as_str())),
                runways,
            })
            .collect()
    }

    /// One that is not for every runway has those in its title that it is for.
    fn head(&self, summary: &CifpProcedureSummary, variant: Variant<'_>) -> ProcedureHead {
        let kind = kind(summary);
        let ident = &summary.procedure_ident;
        let transitions = transitions(summary);
        let split = variant.key != *ident;
        let own = variant.runways.iter();
        let own = own.map(|branch| PublishedRoute::key(ident, Some(&branch.ident)));
        let also = own.filter(|key| *key != variant.key).collect();
        if kind == ProcedureKind::Approach {
            let name = title::approach(ident, summary.route_type);
            let guidance = self
                .levels
                .as_ref()
                .and_then(|levels| levels.of(&summary.airport_ident, ident))
                .unwrap_or(name.guidance);
            return ProcedureHead {
                key: variant.key,
                title: name.title,
                kind,
                runway: name.runway,
                guidance,
                also,
                transitions,
            };
        }
        let served: Vec<(&str, bool)> = variant
            .runways
            .iter()
            .map(|branch| branch.ident.trim_start_matches("RW"))
            .map(|runway| (runway.trim_end_matches('B'), runway.ends_with('B')))
            .collect();
        let names: Vec<&str> = served.iter().map(|(name, _)| *name).collect();
        ProcedureHead {
            key: variant.key,
            title: if split {
                format!("{ident} RW {}", names.join(", "))
            } else {
                ident.clone()
            },
            kind,
            // `09B` stands for both runways 09, so it names no one of them.
            runway: match served.as_slice() {
                [(one, false)] => Some((*one).to_owned()),
                _ => None,
            },
            guidance: ApproachGuidance::Lnav,
            also,
            transitions,
        }
    }
}

fn kind(summary: &CifpProcedureSummary) -> ProcedureKind {
    match summary.kind {
        0 => ProcedureKind::Departure,
        1 => ProcedureKind::Arrival,
        _ => ProcedureKind::Approach,
    }
}

fn transitions(summary: &CifpProcedureSummary) -> Vec<String> {
    let names = enroute(summary).map(|branch| branch.ident.clone());
    names.collect()
}

fn of_runways(summary: &CifpProcedureSummary) -> impl Iterator<Item = &CifpTransitionSummary> {
    summary
        .transitions
        .iter()
        .filter(|branch| branch.phase == RUNWAY_PHASE)
}

fn enroute(summary: &CifpProcedureSummary) -> impl Iterator<Item = &CifpTransitionSummary> {
    summary
        .transitions
        .iter()
        .filter(|branch| branch.phase == ENROUTE_PHASE)
}
