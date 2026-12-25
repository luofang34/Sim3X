//! What the line of a leg is drawn with: a line, dots or arrows, and how far the flight has
//! come with it.
//!
//! A hold is drawn as the pattern that is flown round it, and beside that the way it is
//! entered, which leads round it otherwise.

use alloc::vec;
use alloc::vec::Vec;

use crate::earth::wrap_180;
use crate::legs::{Begin, End, Entry, Pace, Path, Row, Segment};

use super::PlanLeg;

/// An aircraft that crosses the fix of a hold no farther off its inbound course than this
/// flies the pattern at once, degrees.
const ALONG_DEG: f64 = 3.0;

/// What a stroke is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A line.
    Line,
    /// Dots: round a hold that is not flown round now.
    Dots,
    /// Arrows in the direction of flight, one behind the other: round a hold, into it, and
    /// round a procedure turn.
    Arrows,
    /// The same on a line: inbound to the fix of a hold.
    Inbound,
    /// Arrows with gaps between them: along a heading.
    Heading,
}

/// How far the flight has come with a stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// It lies behind.
    Flown,
    /// It is flown now.
    Active,
    /// It is flown later.
    Ahead,
    /// It is flown only if the crew begins the missed approach.
    Missed,
}

/// A part of the plan that is drawn in one way.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// What it is made of.
    pub mark: Mark,
    /// How far the flight has come with it.
    pub phase: Phase,
    /// Its pieces, each beginning where the one before it ends.
    pub pieces: Vec<Segment>,
}

/// A leg and the way it is flown.
#[derive(Clone, Copy)]
pub(super) struct Drawn<'a> {
    pub(super) planned: &'a PlanLeg,
    pub(super) row: &'a Row,
    pub(super) pace: &'a Pace,
    pub(super) phase: Phase,
    /// It is come to out of a procedure turn, and begins with what is left of that.
    pub(super) turns_back: bool,
    /// The aircraft goes round the hold or is on its way into it, behind its fix.
    pub(super) holds: bool,
}

impl Drawn<'_> {
    /// The line of the leg, of a hold once round it, and what it is drawn with.
    pub(super) fn drawn(&self) -> (Vec<Segment>, Vec<Stroke>) {
        let whole = &self.row.segments;
        if self.row.round.is_some() {
            return self.hold();
        }
        let path = self.planned.leg().path();
        let strokes = match self.phase {
            Phase::Flown | Phase::Missed => vec![self.stroke(Mark::Line, whole)],
            _ if matches!(path, Path::Heading { .. }) => vec![self.stroke(Mark::Heading, whole)],
            _ if matches!(path, Path::Reversal { .. }) => {
                let out = self.row.aside().unwrap_or(whole.len());
                self.parted(out, [Mark::Line, Mark::Arrows])
            }
            _ if self.turns_back => self.parted(1, [Mark::Arrows, Mark::Line]),
            _ => vec![self.stroke(Mark::Line, whole)],
        };
        (whole.clone(), strokes)
    }

    fn stroke(&self, mark: Mark, pieces: &[Segment]) -> Stroke {
        Stroke {
            mark,
            phase: self.phase,
            pieces: pieces.to_vec(),
        }
    }

    /// The leg in two parts, the second from its piece `at` on.
    fn parted(&self, at: usize, marks: [Mark; 2]) -> Vec<Stroke> {
        let whole = &self.row.segments;
        let (first, second) = whole.split_at_checked(at).unwrap_or((whole, &[]));
        let parts = [first, second].into_iter().zip(marks);
        let parts = parts.filter(|(pieces, _)| !pieces.is_empty());
        parts
            .map(|(pieces, mark)| self.stroke(mark, pieces))
            .collect()
    }

    /// Once round a hold with arrows, those inbound on a line.
    fn round(&self, pieces: &[Segment]) -> impl Iterator<Item = Stroke> {
        let (inbound, out) = match pieces.split_last() {
            Some((last @ Segment::Line { .. }, out)) => (core::slice::from_ref(last), out),
            _ => (&[][..], pieces),
        };
        let parts = [(Mark::Arrows, out), (Mark::Inbound, inbound)];
        let strokes = parts.map(|(mark, pieces)| self.stroke(mark, pieces));
        strokes
            .into_iter()
            .filter(|stroke| !stroke.pieces.is_empty())
    }

    /// The way to the fix until that is crossed, the pattern, and the way into the pattern
    /// until that is over.
    fn hold(&self) -> (Vec<Segment>, Vec<Stroke>) {
        let round = self.row.round.map(|round| (round.from, round.entry));
        let (from, entry) = round.unwrap_or((0, Entry::Direct));
        let whole = &self.row.segments;
        let (way, first) = whole.split_at_checked(from).unwrap_or((&[], whole));
        let is_pattern = entry == Entry::Direct && self.is_inbound(first);
        let pattern = if is_pattern {
            first.to_vec()
        } else {
            self.pattern()
        };
        let is_in = self.phase == Phase::Active && self.holds;
        let mut strokes = Vec::new();
        if !way.is_empty() && !is_in {
            strokes.push(self.stroke(Mark::Line, way));
        }
        match self.phase {
            Phase::Flown => strokes.push(self.stroke(Mark::Dots, &pattern)),
            Phase::Missed => strokes.push(self.stroke(Mark::Line, &pattern)),
            Phase::Active if is_in && is_pattern => strokes.extend(self.round(&pattern)),
            Phase::Active | Phase::Ahead => {
                // It is flown behind the fix only.
                let ahead = Self {
                    phase: Phase::Ahead,
                    ..*self
                };
                strokes.push(ahead.stroke(Mark::Dots, &pattern));
                if !is_pattern {
                    let entered = if is_in { self } else { &ahead };
                    strokes.extend(entered.round(first));
                }
            }
        }
        (pattern, strokes)
    }

    /// Whether the way round a hold begins on its inbound course.
    fn is_inbound(&self, round: &[Segment]) -> bool {
        let inbound_deg = self.planned.figures(None, true).course_deg;
        let begins = round.first().zip(inbound_deg);
        begins.is_some_and(|(piece, deg)| wrap_180(piece.course_at(0.0) - deg).abs() < ALONG_DEG)
    }

    /// Once round the hold, come to on its inbound course.
    fn pattern(&self) -> Vec<Segment> {
        let planned = self.planned;
        let inbound_deg = planned.figures(None, true).course_deg;
        let begin = planned.place().zip(inbound_deg);
        let row = begin.and_then(|(at, inbound_deg)| {
            Row::of(
                planned.leg(),
                None,
                &Begin::from(at, inbound_deg),
                self.pace,
            )
        });
        row.map(|row| row.segments).unwrap_or_default()
    }
}

/// What stands at the end of a leg that only the crew ends: whether the way goes on behind it
/// in the same procedure, as vectors lead there, or is over with it.
pub(super) fn plate(planned: &PlanLeg, next: Option<&PlanLeg>) -> Option<&'static str> {
    let is_open = *planned.leg().end() == End::Crew && !planned.is_hold();
    let goes_on = next.is_some_and(|next| next.origin == planned.origin);
    is_open.then_some(if goes_on { "Vectors" } else { "MANSEQ" })
}
