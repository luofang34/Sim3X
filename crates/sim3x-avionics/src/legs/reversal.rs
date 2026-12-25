//! Out from a fix, round to the side and back in: a procedure turn.

use alloc::vec::Vec;

use crate::earth::{LatLon, wrap_360};

use super::corner::Shape;
use super::goal::Goal;
use super::pen::Pen;
use super::row::Way;
use super::{Pace, Path, Row, Segment, Side};

/// The angle between the way out and the leg to the side, degrees.
const ASIDE_DEG: f64 = 45.0;
/// The way out and the leg to the side take at least this long, seconds.
const LEAST_S: f64 = 60.0;
/// It is drawn this far within the distance it has to stay in, nautical miles: no aircraft
/// keeps to its line exactly.
const MARGIN_NM: f64 = 0.2;
/// The straight part of the leg to the side, in radii of the turn at its end, from which that
/// turn still ends short of the line inbound.
const SHORT_OF_LINE: f64 = 2.5;

/// What is published of it.
struct Reversal {
    fix: LatLon,
    barb_deg: f64,
    turn: Side,
    within_nm: f64,
}

impl Way<'_> {
    /// To the fix, out along the line inbound, to the side, and back to the turn onto that line.
    pub(super) fn reversed(&self, mut pen: Pen) -> Option<Row> {
        let Path::Reversal {
            barb_deg,
            turn,
            within_nm,
        } = *self.leg.path()
        else {
            return None;
        };
        let reversal = Reversal {
            fix: self.leg.fix()?.at,
            barb_deg,
            turn,
            within_nm,
        };
        pen.direct(reversal.fix, None);
        let mut wide = pen.clone();
        let is_inside = reversal.draw(&mut wide, self.pace);
        let mut out = if is_inside {
            wide
        } else {
            let mut tight = pen;
            tight.go_tight();
            reversal.draw(&mut tight, self.pace);
            tight
        };
        let flown = core::mem::take(&mut out.segments);
        let row = self.inbound(out);
        Some(row.behind(flown))
    }

    /// From the end of the turn back to the turn onto the line of the next leg. Without such
    /// a line the leg ends there.
    pub(super) fn inbound(&self, pen: Pen) -> Row {
        let line = self.next.and_then(Goal::line_of);
        let met = line.and_then(|line| self.met(&line, pen.clone()));
        met.unwrap_or_else(|| Row::ended(pen, None, self.begin.altitude_ft))
    }
}

impl Reversal {
    /// Draws all but the way back to the line. Says no where it does not stay inside its
    /// distance.
    fn draw(&self, pen: &mut Pen, pace: &Pace) -> bool {
        let out_deg = wrap_360(self.barb_deg + self.turn.sign() * ASIDE_DEG);
        let line = Shape::Line {
            through: self.fix,
            course_deg: out_deg,
        };
        pen.join(&line, None, ASIDE_DEG, f64::INFINITY);
        let far_nm = self.within_nm - MARGIN_NM;
        let minute_nm = |deg| pace.ground_kt(deg) * LEAST_S / 3_600.0;
        let aside_nm = minute_nm(self.barb_deg).max(SHORT_OF_LINE * pen.radius_nm);
        // As late as all of it stays inside, but not before a minute is over.
        let least_nm = minute_nm(out_deg).max(pen.at.about(self.fix, out_deg).along_nm);
        let (mut short, mut long) = (least_nm, far_nm.max(least_nm));
        for _ in 0..20 {
            let middle = f64::midpoint(short, long);
            if self.farthest_nm(pen, &line, middle, aside_nm) <= far_nm {
                short = middle;
            } else {
                long = middle;
            }
        }
        let is_inside = self.farthest_nm(pen, &line, short, aside_nm) <= far_nm;
        self.turn_back(pen, &line, short, aside_nm);
        is_inside
    }

    /// The distance from the fix the turn comes to that begins `out_nm` out.
    fn farthest_nm(&self, pen: &Pen, line: &Shape, out_nm: f64, aside_nm: f64) -> f64 {
        let mut pen = pen.clone();
        self.turn_back(&mut pen, line, out_nm, aside_nm);
        match pen.segments.last() {
            Some(Segment::Arc {
                centre, radius_nm, ..
            }) => self.fix.distance_nm(*centre) + radius_nm,
            _ => f64::INFINITY,
        }
    }

    /// To `out_nm` along the line, to the side for `aside_nm`, and round by half a circle.
    fn turn_back(&self, pen: &mut Pen, line: &Shape, out_nm: f64, aside_nm: f64) {
        let place = line.ahead(self.fix, out_nm);
        if line.between_nm(pen.at, place) > 0.0 {
            pen.follow(line, place);
        }
        pen.turn_to(self.barb_deg, None);
        pen.ahead(aside_nm);
        pen.turn(self.turn, 180.0);
    }
}

impl Row {
    /// The piece of a procedure turn that leaves the way out from its fix: the last turn but
    /// the one that leads round. `None` of a way with fewer than two turns.
    #[must_use]
    pub fn aside(&self) -> Option<usize> {
        let pieces = self.segments.iter().enumerate();
        let turns = pieces.filter(|(_, piece)| matches!(piece, Segment::Arc { .. }));
        turns.map(|(index, _)| index).rev().nth(1)
    }

    /// The same way behind `flown`.
    pub(super) fn behind(self, flown: Vec<Segment>) -> Self {
        let mut segments = flown;
        segments.extend(self.segments);
        Self { segments, ..self }
    }
}
