//! A leg as the pieces that are flown.

use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::earth::{LatLon, wrap_360};
use crate::navdata::AltitudeLimit;

use super::corner::{Corner, Shape};
use super::pen::Pen;
use super::{By, End, Leg, Pace, Pair, Path, Round, Segment, Side, hold};

/// How a leg is come to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Begin {
    /// Where the leg before was left.
    pub at: LatLon,
    /// The true course there, degrees.
    pub course_deg: f64,
    /// The fix the leg before ended at.
    pub fix: Option<LatLon>,
    /// What is left of the turn onto this leg.
    pub turning: Option<Segment>,
    /// The altitude there above mean sea level, feet, where it is known.
    pub altitude_ft: Option<f64>,
}

impl Begin {
    /// From a place, on a true course, behind no other leg.
    #[must_use]
    pub const fn from(at: LatLon, course_deg: f64) -> Self {
        Self {
            at,
            course_deg,
            fix: None,
            turning: None,
            altitude_ft: None,
        }
    }
}

/// The pieces of a leg, each beginning where the one before it ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// The pieces.
    pub segments: Vec<Segment>,
    /// The last one goes on beyond where it is drawn to: something other than a place ends
    /// the leg.
    pub open: bool,
    /// It does not meet the line of the next leg, which is flown to from where this one ends.
    pub missed: bool,
    /// Of a hold, the part that goes round.
    pub round: Option<Round>,
    /// How the next leg is come to.
    pub next: Begin,
}

impl Row {
    /// The way along `leg` for an aircraft that comes to it by `begin` and goes on along
    /// `next`. None for a leg that has no such way.
    ///
    /// The turn at a fix between two legs is cut: its first half belongs to the leg before
    /// the fix, its second half to the one behind it.
    #[must_use]
    pub fn of(leg: &Leg, next: Option<&Leg>, begin: &Begin, pace: &Pace) -> Option<Self> {
        let mut pen = Pen::new(begin.at, begin.course_deg, pace);
        if let Some(turning) = begin.turning {
            pen.draw(turning);
        }
        let way = Way {
            leg,
            next,
            begin,
            pace,
        };
        match (leg.path(), leg.place()) {
            (Path::Hold { .. }, _) => hold::row(leg, begin, pace, None),
            (Path::Reversal { .. }, _) => way.reversed(pen),
            (Path::Heading { deg }, _) => way.heading(pen, *deg),
            (_, Some(place)) => way.to_place(pen, place),
            (_, None) => way.along(pen),
        }
    }

    /// The same way with the turn at its end planned for another speed. None unless the piece
    /// `piece`, flown for `along_nm` so far, is the line or the arc of the leg before that
    /// turn, and the turn still lies ahead.
    pub(super) fn recut(
        &self,
        piece: usize,
        along_nm: f64,
        Pair { leg, next }: Pair<'_>,
        pace: &Pace,
    ) -> Option<Self> {
        let (flown, ahead) = self.segments.split_at_checked(piece)?;
        let (last, turn) = ahead.split_first()?;
        let arc = Bend::of(leg).filter(|arc| arc.is_flown_by(last));
        let is_way = arc.is_some() || matches!(last, Segment::Line { .. });
        if !is_way || turn.len() > 1 {
            return None;
        }
        let pen = Pen::new(last.start(), last.course_at(0.0), pace);
        let begin = Begin {
            altitude_ft: self.next.altitude_ft,
            ..Begin::from(pen.at, pen.course_deg)
        };
        let way = Way {
            leg,
            next,
            begin: &begin,
            pace,
        };
        let row = match (leg.place(), leg.path()) {
            (Some(place), _) => way.cut(place, arc).finish(pen),
            (None, Path::Reversal { .. }) => way.inbound(pen),
            (None, _) if *leg.end() == End::NextLeg => way.until_met(pen),
            _ => return None,
        };
        let row = row.behind(flown.to_vec());
        let straight = row.segments.get(piece)?.length_nm();
        (straight > along_nm).then_some(row)
    }

    /// Nautical miles from its beginning to its end.
    #[must_use]
    pub fn length_nm(&self) -> f64 {
        self.segments.iter().map(Segment::length_nm).sum()
    }
}

/// A leg between those beside it.
pub(super) struct Way<'a> {
    pub(super) leg: &'a Leg,
    pub(super) next: Option<&'a Leg>,
    pub(super) begin: &'a Begin,
    pub(super) pace: &'a Pace,
}

impl Leg {
    /// The place it ends at, where it ends at one.
    fn place(&self) -> Option<LatLon> {
        match (self.path(), self.end()) {
            (Path::Course { deg, .. }, End::Length(nm)) => Some(self.fix()?.at.moved(*deg, *nm)),
            _ => self.ends_at().map(|fix| fix.at),
        }
    }
}

impl Way<'_> {
    /// The line of the leg, come to from the fix or the place `from`.
    fn line(&self, from: LatLon) -> Option<Shape> {
        Shape::alone(self.leg).or_else(|| Shape::of(self.leg, from))
    }

    /// To the place the leg ends at.
    fn to_place(&self, mut pen: Pen, place: LatLon) -> Option<Row> {
        if pen.is_at(place) {
            return Some(self.cut(place, None).row(pen, None));
        }
        let line = match self.leg.path() {
            Path::Start | Path::Direct => None,
            _ => self.line(self.begin.fix.unwrap_or(self.begin.at)),
        };
        let is_met = line.is_some_and(|line| {
            let left_nm = line.between_nm(pen.at, place);
            let join_deg = self.pace.turning.join_deg;
            pen.join(&line, self.leg.turn, join_deg, left_nm)
        });
        // What cannot be joined before the place is flown straight to it.
        if !is_met {
            pen.direct(place, self.leg.turn);
            pen.lift();
        }
        let arc = Bend::of(self.leg).filter(|_| is_met);
        Some(self.cut(place, arc).finish(pen))
    }

    /// Along a line that something other than a place ends.
    fn along(&self, mut pen: Pen) -> Option<Row> {
        let begin = self.begin;
        // Behind a corner that was cut the line begins at the corner.
        let corner = begin.turning.and(begin.fix);
        let line = self.line(corner.unwrap_or(begin.at))?;
        let join_deg = self.pace.turning.join_deg;
        pen.join(&line, self.leg.turn, join_deg, f64::INFINITY);
        self.until_ended(pen)
    }

    /// Where a heading leads in this wind.
    fn heading(&self, mut pen: Pen, deg: f64) -> Option<Row> {
        pen.turn_to(self.pace.track_deg(deg), self.leg.turn);
        self.until_ended(pen)
    }

    /// The end at `fix`, come to along `arc` or straight.
    fn cut(&self, fix: LatLon, arc: Option<Bend>) -> Cut<'_> {
        Cut {
            arc,
            ..Cut::at(fix, self.leg, self.next, self.pace, self.begin.altitude_ft)
        }
    }
}

/// The bend of a leg that is an arc.
#[derive(Clone, Copy)]
struct Bend {
    centre: LatLon,
    turn: Side,
}

impl Bend {
    fn of(leg: &Leg) -> Option<Self> {
        match *leg.path() {
            Path::Arc { centre, turn, .. } => Some(Self { centre, turn }),
            _ => None,
        }
    }

    /// Whether `segment` is a part of it.
    fn is_flown_by(self, segment: &Segment) -> bool {
        matches!(segment, Segment::Arc { centre, .. } if *centre == self.centre)
    }

    /// About its centre, as far from it as `at` is.
    fn through(self, at: LatLon) -> Shape {
        Shape::Arc {
            centre: self.centre,
            radius_nm: self.centre.distance_nm(at),
            turn: self.turn,
        }
    }
}

impl Shape {
    /// The line of a leg that follows the same one wherever it is come to from.
    pub(super) fn alone(leg: &Leg) -> Option<Self> {
        let is_fixed = matches!(
            leg.path(),
            Path::Course {
                by: By::To | By::From,
                ..
            } | Path::Arc { .. }
        );
        let fix = leg.fix().filter(|_| is_fixed)?;
        Self::of(leg, fix.at)
    }

    /// The line `leg` follows when it is come to from the fix `from`. None where it has none.
    pub(super) fn of(leg: &Leg, from: LatLon) -> Option<Self> {
        match *leg.path() {
            Path::Track | Path::Direct => {
                let to = leg.fix()?.at;
                (from.distance_nm(to) > 1e-3).then(|| Self::Line {
                    through: from,
                    course_deg: from.course_deg(to),
                })
            }
            Path::Course { deg, by: By::To } => Some(Self::Line {
                through: leg.fix()?.at,
                course_deg: deg,
            }),
            Path::Course { deg, .. } => Some(Self::Line {
                through: from,
                course_deg: deg,
            }),
            Path::Arc { .. } => Some(Bend::of(leg)?.through(leg.fix()?.at)),
            _ => None,
        }
    }
}

/// The altitude an aircraft at `altitude_ft` has once it keeps `limit`.
fn kept(limit: AltitudeLimit, altitude_ft: Option<f64>) -> Option<f64> {
    match limit {
        AltitudeLimit::At(ft) => Some(ft),
        AltitudeLimit::AtOrAbove(least) => Some(altitude_ft.map_or(least, |ft| ft.max(least))),
        AltitudeLimit::AtOrBelow(most) => altitude_ft.map(|ft| ft.min(most)),
        AltitudeLimit::Between(least, most) => {
            Some(altitude_ft.map_or(least, |ft| ft.min(most).max(least)))
        }
    }
}

/// The end of a leg at its fix.
struct Cut<'a> {
    fix: LatLon,
    /// Of a leg that is an arc.
    arc: Option<Bend>,
    out: Option<Shape>,
    next: Option<&'a Leg>,
    pace: &'a Pace,
    altitude_ft: Option<f64>,
}

impl<'a> Cut<'a> {
    /// The end of `leg` at `fix`, before `next`, for an aircraft that began it at
    /// `altitude_ft`.
    fn at(
        fix: LatLon,
        leg: &Leg,
        next: Option<&'a Leg>,
        pace: &'a Pace,
        altitude_ft: Option<f64>,
    ) -> Self {
        let next = next.filter(|_| !leg.overfly);
        Self {
            fix,
            arc: None,
            out: next.and_then(|next| Shape::of(next, fix)),
            next,
            pace,
            altitude_ft: leg
                .altitude
                .map_or(altitude_ft, |limit| kept(limit, altitude_ft)),
        }
    }

    /// Goes on to the fix, or to the turn before it.
    fn finish(&self, mut pen: Pen) -> Row {
        let left = pen.at.distance_nm(self.fix);
        let into = match self.arc {
            Some(arc) => arc.through(pen.at),
            None => Shape::Line {
                through: self.fix,
                course_deg: if left > 1e-6 {
                    wrap_360(self.fix.course_deg(pen.at) + 180.0)
                } else {
                    pen.course_deg
                },
            },
        };
        let Some(turn) = self.corner(&pen, &into) else {
            pen.follow(&into, self.fix);
            return self.row(pen, None);
        };
        pen.follow(&into, turn.begin);
        pen.radius_nm = turn.radius_nm;
        pen.turn(turn.turn, turn.sweep_deg / 2.0);
        let rest = pen.turned(turn.turn, turn.sweep_deg / 2.0);
        self.row(pen, Some(rest))
    }

    fn row(&self, pen: Pen, turning: Option<Segment>) -> Row {
        Row {
            next: Begin {
                at: pen.at,
                course_deg: pen.course_deg,
                fix: Some(self.fix),
                turning,
                altitude_ft: self.altitude_ft,
            },
            segments: pen.segments,
            open: false,
            missed: false,
            round: None,
        }
    }

    /// The turn onto the next leg, if it can be cut from where `pen` is on `into`.
    fn corner(&self, pen: &Pen, into: &Shape) -> Option<Corner> {
        let (next, out) = (self.next?, self.out?);
        let left_nm = into.between_nm(pen.at, self.fix);
        let room_nm = next
            .place()
            .map_or(f64::INFINITY, |to| out.between_nm(self.fix, to));
        let turning = self.pace.turning;
        pen.corner(self.fix, into, &out, |turn| {
            next.turn.is_none_or(|side| side == turn.turn)
                && turn.sweep_deg <= turning.most_deg
                && turn.lead_nm <= turning.most_nm.min(left_nm)
                && turn.follow_nm <= room_nm
        })
    }
}
