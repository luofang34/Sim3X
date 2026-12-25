//! The flight plan: its legs, where they came from and the procedures in it.

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::earth::LatLon;
use crate::navdata::{
    ApproachGuidance, NavDb, NavPoint, PointKind, ProcedureHead, ProcedureKind, ProcedureLeg,
};

use super::approach::runway_end;
use super::{LegFigures, PlanLeg, PointOrigin};

/// A terminal procedure in the plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadedProcedure {
    /// The airport it belongs to.
    pub airport: String,
    /// The database's name for it.
    pub key: String,
    /// What a pilot calls it.
    pub title: String,
    /// What it is.
    pub kind: ProcedureKind,
    /// The guidance of an approach.
    pub guidance: ApproachGuidance,
    /// The transition; none is vectors to final.
    pub transition: Option<String>,
    /// The runway it serves.
    pub runway: Option<String>,
    /// The true course of that runway, degrees.
    pub runway_deg: Option<f64>,
    /// The destination an approach stands in the place of.
    pub replaced: Option<Box<PlanLeg>>,
}

impl LoadedProcedure {
    pub(in crate::suite) fn localizer_khz(&self, db: &dyn NavDb) -> Option<u32> {
        let airport = db.airport(&self.airport)?;
        let aid = airport.approach_localizer(&self.title, self.runway.as_deref()?)?;
        Some(aid.khz)
    }

    pub(super) fn of(
        airport: &str,
        head: &ProcedureHead,
        transition: Option<String>,
        db: &dyn NavDb,
    ) -> Self {
        let course_of = |runway: &str| Some(runway_end(&db.airport(airport)?, runway)?.course_deg);
        Self {
            airport: airport.to_owned(),
            key: head.key.clone(),
            title: head.title.clone(),
            kind: head.kind,
            guidance: head.guidance,
            transition,
            runway: head.runway.clone(),
            runway_deg: head.runway.as_deref().and_then(course_of),
            replaced: None,
        }
    }
}

/// A flight plan.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct FlightPlan {
    /// The pilot's name for it; without one it is called by its ends.
    pub name: Option<String>,
    /// Its legs in order.
    pub legs: Vec<PlanLeg>,
    /// The procedures in it.
    pub procedures: Vec<LoadedProcedure>,
    /// The fuel flow the pilot planned it with, gallons an hour.
    pub fuel_gph: Option<f64>,
    /// The speed the pilot planned it with, knots.
    pub speed_kt: Option<f64>,
}

impl FlightPlan {
    /// Straight from one of `points` to the next.
    #[must_use]
    pub fn through(points: impl IntoIterator<Item = NavPoint>) -> Self {
        Self {
            legs: points.into_iter().map(PlanLeg::to).collect(),
            ..Self::default()
        }
    }

    /// The points of its legs in order, one at which several legs follow each other once.
    pub fn points(&self) -> impl DoubleEndedIterator<Item = &NavPoint> + Clone {
        self.named().map(|(_, point)| point)
    }

    /// Its [points](Self::points), each with the index of the first leg there.
    fn named(&self) -> impl DoubleEndedIterator<Item = (usize, &NavPoint)> + Clone {
        let legs = self.legs.iter().enumerate();
        legs.filter_map(|(index, leg)| {
            let before = index.checked_sub(1).and_then(|index| self.legs.get(index));
            let before = before.and_then(PlanLeg::point);
            leg.point()
                .filter(|point| before.is_none_or(|before| !is_at(before, point)))
                .map(|point| (index, point))
        })
    }

    /// Which of its [points](Self::points) the leg `index` is flown to, counted from zero:
    /// the one it ends at, or the next where it ends at none. None behind the last.
    #[must_use]
    pub fn point_flown_to(&self, index: usize) -> Option<usize> {
        let leg = self.legs.get(index)?;
        let begun = self
            .named()
            .take_while(|(first, _)| *first <= index)
            .count();
        match leg.ends_at() {
            Some(_) => begun.checked_sub(1),
            None => (begun < self.named().count()).then_some(begun),
        }
    }

    /// The plan's title: its name, or its first and last points.
    #[must_use]
    pub fn title(&self) -> String {
        if let Some(name) = &self.name {
            return name.clone();
        }
        let mut points = self.points();
        let first = points.next();
        let last = self.replaced_destination().or(points.next_back());
        match (first, last) {
            (Some(first), Some(last)) if self.legs.len() > 1 => {
                format!("{}-{}", first.ident, last.ident)
            }
            (Some(only), _) => only.ident.clone(),
            _ => "Empty".to_owned(),
        }
    }

    /// The airport the plan ends at, also while an approach stands in its place.
    #[must_use]
    pub fn destination(&self) -> Option<&NavPoint> {
        let airport = |point: &&NavPoint| point.kind == PointKind::Airport;
        self.replaced_destination()
            .or_else(|| self.points().rfind(airport))
    }

    /// The end of the plan that the approach stands in the place of.
    fn replaced_destination(&self) -> Option<&NavPoint> {
        let approach = self.procedure(ProcedureKind::Approach)?;
        approach.replaced.as_ref()?.point()
    }

    /// Course and length of every leg as it lies in the plan.
    #[must_use]
    pub fn figures(&self) -> Vec<LegFigures> {
        let mut from: Option<LatLon> = None;
        let mut ended = true;
        let mut figures = |leg: &PlanLeg| {
            let figures = leg.figures(from, ended);
            let end = leg.known_end();
            ended = end.is_some();
            from = end.or(from);
            figures
        };
        self.legs.iter().map(&mut figures).collect()
    }

    /// Length of the whole plan, nautical miles.
    #[must_use]
    pub fn length_nm(&self) -> f64 {
        self.figures().iter().filter_map(|leg| leg.nm).sum()
    }

    /// The procedure of `kind` in the plan.
    #[must_use]
    pub fn procedure(&self, kind: ProcedureKind) -> Option<&LoadedProcedure> {
        self.procedures.iter().find(|loaded| loaded.kind == kind)
    }

    pub(super) fn insert(&mut self, index: usize, legs: Vec<PlanLeg>) {
        let at = index.min(self.legs.len());
        self.legs.splice(at..at, legs);
        // A point that follows itself makes a leg without a course. The legs of a procedure
        // stay whole: each procedure can be taken out without the others.
        self.legs.dedup_by(|b, a| {
            let is_loose = |leg: &PlanLeg| !matches!(leg.origin, PointOrigin::Procedure(_));
            let is_double = a.point().zip(b.point()).is_some_and(|(a, b)| is_at(a, b));
            is_loose(a) && is_loose(b) && is_double
        });
    }

    /// Takes a procedure out; the airport an approach stood in for comes back at the end.
    pub(super) fn remove_procedure(&mut self, kind: ProcedureKind) {
        let taken = self.procedures.iter().position(|p| p.kind == kind);
        let taken = taken.map(|index| self.procedures.remove(index));
        self.legs
            .retain(|leg| leg.origin != PointOrigin::Procedure(kind));
        if let Some(airport) = taken.and_then(|loaded| loaded.replaced) {
            self.insert(self.legs.len(), alloc::vec![*airport]);
        }
    }

    /// Puts `legs` where a procedure of its kind belongs: a departure after the airport it
    /// leaves, an arrival before the airport or the approach it leads to, and an approach at
    /// the end, in the place of the airport the plan ends at.
    pub(super) fn load(&mut self, mut loaded: LoadedProcedure, legs: Vec<ProcedureLeg>) {
        let kind = loaded.kind;
        self.remove_procedure(kind);
        let legs: Vec<PlanLeg> = legs
            .into_iter()
            .map(|leg| PlanLeg::published(leg, kind))
            .collect();
        let served = |leg: &PlanLeg| leg.ident() == loaded.airport;
        let at = match kind {
            ProcedureKind::Departure => {
                let left = self.legs.iter().position(served);
                left.map_or(0, |index| index + 1)
            }
            ProcedureKind::Arrival => {
                let approach = PointOrigin::Procedure(ProcedureKind::Approach);
                let begins = self.legs.iter().position(|leg| leg.origin == approach);
                begins
                    .or_else(|| self.legs.iter().rposition(served))
                    .unwrap_or(self.legs.len())
            }
            ProcedureKind::Approach => {
                let last = self.legs.last().and_then(PlanLeg::point);
                if last.is_some_and(|point| point.kind == PointKind::Airport) {
                    loaded.replaced = self.legs.pop().map(Box::new);
                }
                self.legs.len()
            }
        };
        self.insert(at, legs);
        self.procedures.push(loaded);
    }

    /// The plan flown the other way, without its procedures.
    #[must_use]
    pub fn inverted(&self) -> Self {
        let mut legs: Vec<PlanLeg> = self
            .legs
            .iter()
            .filter(|leg| !matches!(leg.origin, PointOrigin::Procedure(_)))
            .cloned()
            .collect();
        legs.reverse();
        for leg in &mut legs {
            leg.set_limit(None);
        }
        Self {
            legs,
            procedures: Vec::new(),
            ..self.clone()
        }
    }
}

pub(super) fn is_at(a: &NavPoint, b: &NavPoint) -> bool {
    a.ident == b.ident && a.at == b.at
}
