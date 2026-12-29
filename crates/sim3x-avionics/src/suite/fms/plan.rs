//! The flight plan: its legs, where they came from and the procedures in it.

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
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

/// What a unit makes of a procedure that it loads into a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Loading {
    /// It takes the final course of an approach and nothing else.
    pub(super) final_only: bool,
    /// The destination is flown over before an approach that no arrival leads to. Otherwise the
    /// approach stands in its place.
    pub(super) over_destination: bool,
    /// The legs of a missed approach that are in the plan stay before the new approach.
    pub(super) keeps_missed: bool,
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
        match self.ends() {
            [Some(first), Some(last)] => format!("{}-{}", first.ident, last.ident),
            [None, Some(only)] => only.ident.to_string(),
            [_, None] => "Empty".to_owned(),
        }
    }

    /// The points it begins and ends at, the latter also while an approach stands in its place.
    /// A plan of one point only ends.
    #[must_use]
    pub fn ends(&self) -> [Option<&NavPoint>; 2] {
        let mut points = self.points();
        let first = points.next();
        let last = self.end_before_approach().or(points.next_back());
        if self.legs.len() > 1 && last.is_some() {
            [first, last]
        } else {
            [None, first]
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

    /// Where the plan would end without its approach: at the airport that stands in the place
    /// of, or that is flown over before it.
    fn end_before_approach(&self) -> Option<&NavPoint> {
        self.replaced_destination().or_else(|| {
            let before = self.place_of_approach()?.checked_sub(1)?;
            let before = self.legs.get(before)?.point();
            before.filter(|point| point.kind == PointKind::Airport)
        })
    }

    /// The place of the first leg that came with an approach.
    fn place_of_approach(&self) -> Option<usize> {
        let approach = PointOrigin::Procedure(ProcedureKind::Approach);
        self.legs.iter().position(|leg| leg.origin == approach)
    }

    /// The place at which the procedure of `kind` in the plan begins: that of an approach is
    /// behind a missed approach that stays before it.
    #[must_use]
    pub fn begin_of(&self, kind: ProcedureKind) -> Option<usize> {
        let origin = PointOrigin::Procedure(kind);
        let is_first = |leg: &PlanLeg| leg.origin == origin && !leg.role().is_missed();
        self.legs.iter().position(is_first)
    }

    /// Its destination is flown over before its approach.
    pub(super) fn is_over_destination(&self) -> bool {
        self.replaced_destination().is_none() && self.end_before_approach().is_some()
    }

    /// Leaves of the approach what comes with the missed approach that is flown along the leg
    /// at `flown`: its legs, and those of others that stayed before it.
    pub(super) fn leave_missed(&mut self, flown: usize) {
        let more = self.legs.iter().skip(flown);
        let end = flown + more.take_while(|leg| leg.role().is_missed()).count();
        let approach = PointOrigin::Procedure(ProcedureKind::Approach);
        let legs = core::mem::take(&mut self.legs).into_iter().enumerate();
        let stays = |(place, leg): &(usize, PlanLeg)| {
            leg.origin != approach || (*place < end && leg.role().is_missed())
        };
        self.legs = legs.filter(stays).map(|(_, leg)| leg).collect();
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
            is_loose(a) && is_loose(b) && is_double && a.is_hold() == b.is_hold()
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
        let last = self.legs.last_mut().filter(|leg| leg.is_airport());
        if let Some(last) = last.filter(|_| kind == ProcedureKind::Approach) {
            last.fly_over(false);
        }
        self.drop_loose_holds();
    }

    /// Takes out the airport that is flown over before the approach, which stands in its place
    /// from now on.
    fn replace_destination(&mut self) {
        let before = self.place_of_approach().and_then(|at| at.checked_sub(1));
        let before = before.filter(|at| self.legs.get(*at).is_some_and(PlanLeg::is_airport));
        let mut loaded = self.procedures.iter_mut();
        let approach = loaded.find(|loaded| loaded.kind == ProcedureKind::Approach);
        if let Some((at, approach)) = before.zip(approach) {
            let mut airport = self.legs.remove(at);
            airport.fly_over(false);
            approach.replaced = Some(Box::new(airport));
        }
    }

    /// Puts `legs` where a procedure of its kind belongs: a departure after the airport it
    /// leaves, an arrival before the airport or the approach it leads to, and an approach at
    /// the end, in the place of the airport the plan ends at or behind it.
    pub(super) fn load(
        &mut self,
        mut loaded: LoadedProcedure,
        legs: Vec<ProcedureLeg>,
        how: Loading,
    ) {
        let kind = loaded.kind;
        let stay: Vec<PlanLeg> = if how.keeps_missed && kind == ProcedureKind::Approach {
            let before = self.begin_of(ProcedureKind::Approach);
            let before = before.unwrap_or(self.legs.len());
            let legs = self.legs.iter().take(before);
            legs.filter(|leg| leg.role().is_missed()).cloned().collect()
        } else {
            Vec::new()
        };
        self.remove_procedure(kind);
        let legs: Vec<PlanLeg> = legs
            .into_iter()
            .map(|leg| PlanLeg::published(leg, kind))
            .collect();
        let served = |leg: &PlanLeg| !leg.is_hold() && leg.ident() == loaded.airport;
        let at = match kind {
            ProcedureKind::Departure => {
                let left = self.legs.iter().position(served);
                left.map_or(0, |index| index + 1)
            }
            ProcedureKind::Arrival => {
                self.replace_destination();
                self.begin_of(ProcedureKind::Approach)
                    .or_else(|| self.legs.iter().rposition(served))
                    .unwrap_or(self.legs.len())
            }
            ProcedureKind::Approach => {
                let is_led_to = self.procedure(ProcedureKind::Arrival).is_some();
                if let Some(mut airport) =
                    self.legs.pop_if(|leg| leg.is_airport() && !leg.is_hold())
                {
                    if how.over_destination && !is_led_to {
                        airport.fly_over(true);
                        self.legs.push(airport);
                    } else {
                        loaded.replaced = Some(Box::new(airport));
                    }
                }
                self.legs.extend(stay);
                self.legs.len()
            }
        };
        self.insert(at, legs);
        self.procedures.push(loaded);
    }

    /// The plan flown the other way, without its procedures, the holds of the crew and the
    /// waypoints that it has put along the way (190-01004-03 Rev. P, sec. 4.3.2).
    #[must_use]
    pub fn inverted(&self) -> Self {
        let stays = |leg: &&PlanLeg| {
            let is_loose = !matches!(leg.origin, PointOrigin::Procedure(_));
            is_loose && !leg.is_hold() && !leg.is_along_track()
        };
        let mut legs: Vec<PlanLeg> = self.legs.iter().filter(stays).cloned().collect();
        legs.reverse();
        // The way to a point leads to the one before it now, and stays on its airway.
        let mut way = PointOrigin::Pilot;
        for leg in &mut legs {
            leg.set_limit(None);
            core::mem::swap(&mut leg.origin, &mut way);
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
