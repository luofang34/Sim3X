//! The lines of a plan as they are drawn: the way that is flown, with its turns, its holds
//! and its arcs.

mod kept;

use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::earth::LatLon;
use crate::legs::{Begin, Pace, Path, Row, Segment};
use crate::navdata::FixRole;
use crate::sensed::GpsFix;

use super::strokes::{Drawn, Mark, Phase, Stroke, plate};
use super::{Aboard, Navigation, PlanLeg};

pub(super) use kept::KeptLines;
use kept::{Flight, Others};

/// Slower than this an aircraft does not fly the turns ahead, and they are drawn as for
/// `DRAWN_FOR_KT`, knots.
const FLIES_KT: f64 = 50.0;
/// The speed turns are drawn for while the aircraft does not tell its own, knots.
const DRAWN_FOR_KT: f64 = 100.0;
/// How far a held course is drawn on both sides of its point, nautical miles.
const HELD_NM: f64 = 60.0;

/// The line of a leg.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LegLine {
    /// Index of the leg in the plan. None for the one to a point outside of it.
    pub index: Option<usize>,
    /// It is the leg being flown.
    pub is_active: bool,
    /// Of the leg being flown, how far before its end the aircraft is abeam of it, nautical
    /// miles, and of a held course how far before its point; negative behind it.
    pub to_go_nm: Option<f64>,
    /// Its pieces, each beginning where the one before it ends; of a hold, once round its
    /// pattern, and of a held course the one to its point and the one behind it.
    pub pieces: Vec<Segment>,
    /// What it is drawn with, with the way into a hold.
    pub strokes: Vec<Stroke>,
    /// What stands at its end where only the crew ends it.
    pub plate: Option<&'static str>,
    /// It has no line, so it is neither drawn nor flown: there is no way along it, or it
    /// is not known where it begins.
    pub is_unflown: bool,
}

/// A place on the line of a leg, with the true course there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnLine {
    /// The place.
    pub at: LatLon,
    /// The course, degrees.
    pub course_deg: f64,
}

impl LegLine {
    /// Nautical miles from its beginning to its end.
    #[must_use]
    pub fn length_nm(&self) -> f64 {
        self.pieces.iter().map(Segment::length_nm).sum()
    }

    /// The place `to_go_nm` before its end. None before its beginning.
    #[must_use]
    pub fn before_end(&self, to_go_nm: f64) -> Option<OnLine> {
        let mut left_nm = to_go_nm;
        for piece in self.pieces.iter().rev() {
            let along_nm = piece.length_nm() - left_nm;
            if along_nm >= 0.0 {
                return Some(OnLine {
                    at: piece.place(along_nm),
                    course_deg: piece.course_at(along_nm),
                });
            }
            left_nm = -along_nm;
        }
        None
    }

    fn unflown(index: Option<usize>) -> Self {
        Self {
            index,
            is_unflown: true,
            ..Self::default()
        }
    }

    fn through<const N: usize>(places: [LatLon; N], phase: Phase) -> Self {
        let ends = places.iter().zip(places.iter().skip(1));
        let pieces = ends.map(|(from, to)| Segment::Line {
            from: *from,
            course_deg: from.course_deg(*to),
            length_nm: from.distance_nm(*to),
        });
        let pieces: Vec<_> = pieces.collect();
        let whole = Stroke {
            mark: Mark::Line,
            phase,
            pieces: pieces.clone(),
        };
        Self {
            pieces,
            strokes: [whole].into(),
            ..Self::default()
        }
    }

    fn of(drawn: &Drawn<'_>, next: Option<&PlanLeg>) -> Self {
        let (pieces, strokes) = drawn.drawn();
        Self {
            pieces,
            strokes,
            plate: plate(drawn.planned, next),
            ..Self::default()
        }
    }
}

/// Whether `planned` is a procedure turn.
const fn turns_back(planned: &PlanLeg) -> bool {
    matches!(planned.leg().path(), Path::Reversal { .. })
}

/// How the leg behind `planned`, which is not flown, is come to: from the place that one ends
/// at, along `next`.
fn begin_behind(planned: &PlanLeg, next: Option<&PlanLeg>) -> Option<Begin> {
    let place = planned.place()?;
    let course = next.and_then(|next| next.figures(Some(place), true).course_deg);
    Some(Begin {
        fix: Some(place),
        ..Begin::from(place, course.unwrap_or_default())
    })
}

/// The lines of a plan in the order they are flown.
#[derive(Debug, Clone)]
pub struct PlanLines {
    /// Those of the legs that are not flown now.
    others: Arc<Others>,
    /// That of the one that is.
    active: Option<LegLine>,
}

impl PlanLines {
    /// One after the other.
    pub fn iter(&self) -> impl Iterator<Item = &LegLine> + Clone {
        let Others { before, behind, .. } = &*self.others;
        before.iter().chain(&self.active).chain(behind)
    }

    /// Whether what is drawn of these lines is still what was drawn of `before`.
    #[must_use]
    pub fn are_still(&self, before: &Self) -> bool {
        self.are_kept_since(before) && self.strokes() == before.strokes()
    }

    /// Whether the legs that are not flown have the very lines that they had in `before`.
    pub(super) fn are_kept_since(&self, before: &Self) -> bool {
        Arc::ptr_eq(&self.others, &before.others)
    }

    /// What the leg that is flown is drawn with. How far there is to go on it changes in every
    /// step and is not drawn.
    fn strokes(&self) -> Option<&[Stroke]> {
        self.active.as_ref().map(|line| &*line.strokes)
    }
}

impl Navigation {
    /// The lines of the plan, and that of the leg being flown where it leads elsewhere.
    pub(in crate::suite) fn lines(&self, fix: Option<&GpsFix>, aboard: Aboard<'_>) -> PlanLines {
        let flight = self.flight(fix, aboard);
        let kept = self.kept.of(self, &flight);
        PlanLines {
            others: kept.unwrap_or_else(|| Arc::new(self.others(flight))),
            active: self.active(fix.map(|fix| fix.at), &flight),
        }
    }

    /// Works out the lines of the legs that are not flown, if others than those that are kept are
    /// to be drawn now.
    pub(in crate::suite) fn keep_lines(&mut self, fix: Option<&GpsFix>, aboard: Aboard<'_>) {
        let flight = self.flight(fix, aboard);
        if self.kept.of(self, &flight).is_none() {
            self.kept = KeptLines::new(Arc::new(self.others(flight)));
        }
    }

    fn flight(&self, fix: Option<&GpsFix>, aboard: Aboard<'_>) -> Flight {
        let flies = fix.filter(|fix| fix.ground_speed_kt >= FLIES_KT);
        Flight {
            // Before there is a position nobody knows whether the leg can be flown.
            is_unflown: fix.is_some_and(|fix| !self.can_be_flown(fix, aboard)),
            is_fast: flies.is_some(),
            bank_deg: aboard.banks.greatest_deg,
            pace: flies.map_or_else(
                || self.pace_at(DRAWN_FOR_KT, aboard),
                |fix| self.pace(fix, aboard),
            ),
        }
    }

    /// The lines of the legs that are not flown now.
    fn others(&self, flight: Flight) -> Others {
        let lines = if self.flies_procedures {
            let all = self.plan.legs.len();
            let before = 0..self.active_index().unwrap_or(all);
            let before = self.chained(before, None, &flight.pace);
            [before, self.behind(&flight)]
        } else {
            [self.straight_lines(), Vec::new()]
        };
        Others::new(self, flight, lines)
    }

    /// Those behind the leg that is flown.
    fn behind(&self, flight: &Flight) -> Vec<LegLine> {
        let Some((leg, next)) = self.leg.as_ref().zip(self.next_index()) else {
            return Vec::new();
        };
        let begin = match &self.flown {
            Some(flown) => Some((&leg.to, Some(flown.row().next))),
            None if flight.is_unflown => {
                let behind = self.leg_at(next);
                Some((&leg.to, begin_behind(&leg.to, behind.as_ref())))
            }
            None => None,
        };
        self.chained(next..self.plan.legs.len(), begin, &flight.pace)
    }

    /// The line of the leg that is flown.
    fn active(&self, here: Option<LatLon>, flight: &Flight) -> Option<LegLine> {
        let leg = self.leg.as_ref()?;
        self.active_line(here, flight.is_unflown, || {
            if !self.flies_procedures {
                let ends = [leg.from?, leg.to.place()?];
                return Some(LegLine::through(ends, Phase::Active));
            }
            let flown = self.flown.as_ref()?;
            let active = self.active_index();
            let before = active.and_then(|index| self.leg_at(index.checked_sub(1)?));
            let drawn = Drawn {
                planned: &leg.to,
                row: flown.row(),
                pace: &flight.pace,
                phase: Phase::Active,
                turns_back: flown.is_turned_onto() && before.as_ref().is_some_and(turns_back),
                holds: flown.is_holding(),
            };
            let next = self.next_index().and_then(|index| self.leg_at(index));
            Some(LegLine::of(&drawn, next.as_ref()))
        })
    }

    /// How far the flight has come with the plan's leg `index`, which is not the one flown.
    fn phase_of(&self, index: usize) -> Phase {
        let is_missed = |leg: &PlanLeg| leg.role().is_missed();
        let climbs_out = self.leg.as_ref().is_some_and(|leg| is_missed(&leg.to));
        let active = self.active_index();
        // The missed approach of another approach that follows the one that is flown.
        let mut between = self.plan.legs.iter().take(index).skip(active.unwrap_or(0));
        let is_ahead = climbs_out && !between.any(|leg| !is_missed(leg));
        if active.is_some_and(|active| index < active) {
            Phase::Flown
        } else if !is_ahead && self.plan.legs.get(index).is_some_and(is_missed) {
            Phase::Missed
        } else {
            Phase::Ahead
        }
    }

    /// The lines of the plan's legs in `range`, the first of them come to from another leg by
    /// `begin`, or by none that is known. Nothing leads to the point a plan begins at, and it
    /// has no line.
    fn chained(
        &self,
        range: core::ops::Range<usize>,
        begin: Option<(&PlanLeg, Option<Begin>)>,
        pace: &Pace,
    ) -> Vec<LegLine> {
        let mut lines = Vec::new();
        let mut is_back = begin.is_some_and(|(before, _)| turns_back(before));
        let mut is_unflown = begin.is_some_and(|(_, begin)| begin.is_none());
        let mut begin = begin.and_then(|(_, begin)| begin);
        let mut index = Some(range.start);
        while let Some(at) = index.filter(|at| range.contains(at))
            && let Some(planned) = self.leg_at(at)
        {
            index = self.index_behind(at, planned.ends_at());
            // The missed approach begins behind its point, whatever follows.
            let is_missed_point = planned.role() == FixRole::MissedApproachPoint;
            let next = index.and_then(|index| self.leg_at(index));
            let into = next.as_ref().filter(|_| !is_missed_point);
            let is_turn = is_back && begin.is_some_and(|begin| begin.turning.is_some());
            is_back = turns_back(&planned);
            // A way of more pieces than there is room for is not drawn, as one that cannot be flown.
            let row = begin.and_then(|begin| {
                let row = Row::of(planned.leg(), into.map(PlanLeg::leg), &begin, pace);
                row.ok().flatten()
            });
            is_unflown = row.is_none() && (is_unflown || begin.is_some());
            if is_unflown {
                lines.push(LegLine::unflown(Some(at)));
            }
            begin = match &row {
                Some(row) => Some(row.next),
                None => begin_behind(&planned, next.as_ref()),
            };
            lines.extend(row.map(|row| {
                let drawn = Drawn {
                    planned: &planned,
                    row: &row,
                    pace,
                    phase: self.phase_of(at),
                    turns_back: is_turn,
                    holds: false,
                };
                LegLine {
                    index: Some(at),
                    ..LegLine::of(&drawn, next.as_ref())
                }
            }));
        }
        lines
    }

    /// Those of a plan that is a row of places.
    fn straight_lines(&self) -> Vec<LegLine> {
        let active = self.active_index();
        let places = self.plan.legs.iter().map(PlanLeg::place);
        let ends = (1..).zip(places.clone().zip(places.skip(1)));
        let others = ends.filter(|(index, _)| Some(*index) != active);
        let lines = others.filter_map(|(index, (from, to))| {
            Some(LegLine {
                index: Some(index),
                ..LegLine::through([from?, to?], self.phase_of(index))
            })
        });
        lines.collect()
    }

    /// The line of the leg being flown: the course that is held, or else its `own` unless it
    /// `is_unflown`.
    fn active_line(
        &self,
        here: Option<LatLon>,
        is_unflown: bool,
        own: impl FnOnce() -> Option<LegLine>,
    ) -> Option<LegLine> {
        let (line, to_go_nm) = match self.held_line(here) {
            Some(held) => held,
            None if is_unflown => (LegLine::unflown(None), None),
            None => {
                let flown = self.flown.as_ref();
                let to_go_nm = here.zip(flown).map(|(here, flown)| flown.to_go_nm(here));
                (own()?, to_go_nm)
            }
        };
        Some(LegLine {
            index: self.active_index(),
            is_active: true,
            to_go_nm,
            ..line
        })
    }

    /// The course the pilot holds, which runs through its point, and how far before that the
    /// aircraft is.
    fn held_line(&self, here: Option<LatLon>) -> Option<(LegLine, Option<f64>)> {
        self.obs_deg()?;
        let course_deg = self.guidance?.shown_deg;
        let to = self.leg.as_ref()?.to.place()?;
        let end = |turned: f64| to.moved(course_deg + turned, HELD_NM);
        let to_go_nm = here.map(|here| -here.about(to, course_deg).along_nm);
        let line = LegLine::through([end(180.0), to, end(0.0)], Phase::Active);
        Some((line, to_go_nm))
    }
}
