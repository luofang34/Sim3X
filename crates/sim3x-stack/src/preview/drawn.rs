//! The map beside the points of a way: its lines, its points and the aircraft.

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::array;
use core::cmp::Reverse;
use core::iter::once;

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::legs::{End, Segment};
use sim3x_avionics::suite::fms::{Navigation, Phase, PlanLeg, PlanLines};
use sim3x_lines::Direction;
use sim3x_navigator::{
    MapRange, PreviewAsked, PreviewCorner, PreviewMap, PreviewMark, PreviewOf, PreviewRow,
};

use crate::stations::Here;

/// What stays free at both sides of the way and over and under it, for the words at its points,
/// in lengths of the scale.
const FREE: [f64; 2] = [0.9, 0.5];
/// Corners of a line that lie closer together are one, in lengths of the scale.
const CLOSE: f32 = 0.03;
/// How far a bend turns between two corners, degrees.
const BEND_DEG: f64 = 15.0;
/// How long a straight piece is between two corners, nautical miles. On the map a great circle
/// is bent.
const STRAIGHT_NM: f64 = 100.0;

/// The map that was drawn last. It is nothing that the databases told: without it, it is drawn
/// again and is the same.
#[derive(Debug, Clone, Default)]
pub(crate) struct KeptMap(pub(super) Option<Arc<Drawn>>);

#[cfg(test)]
impl KeptMap {
    /// Whether it is the very map that `before` is.
    pub(crate) fn is_that_of(&self, before: &Self) -> bool {
        let both = self.0.as_ref().zip(before.0.as_ref());
        both.is_some_and(|(one, other)| Arc::ptr_eq(one, other))
    }
}

impl PartialEq for KeptMap {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A map, with all that it was drawn from.
#[derive(Debug)]
pub(super) struct Drawn {
    of: PreviewOf,
    range: Option<MapRange>,
    /// The points of the way, and those of the ways to it that were not chosen.
    points: Vec<Vec<PreviewRow>>,
    /// The lines of each of them.
    lines: Vec<PlanLines>,
    sheet: Sheet,
    /// The map without the aircraft, which is elsewhere in every step.
    map: PreviewMap,
}

/// Places in lengths of the scale from the middle of the map.
#[derive(Debug, Clone, Copy)]
struct Sheet {
    middle: LatLon,
    scale_nm: f64,
}

impl Sheet {
    /// The one with all of `places` on a map that is so wide and high.
    fn around(places: &[LatLon], [wide, high]: [f32; 2]) -> Option<Self> {
        let first = Self {
            middle: *places.first()?,
            scale_nm: 1.0,
        };
        let [east, north] = first.reach(places);
        let centre = east.iter().sum::<f64>() / 2.0;
        let up = north.iter().sum::<f64>() / 2.0;
        let course_deg = wrap_360(libm::atan2(centre, up).to_degrees());
        let sheet = Self {
            middle: first.middle.moved(course_deg, libm::hypot(centre, up)),
            ..first
        };
        let far = |[from, to]: [f64; 2]| from.abs().max(to.abs()) * 2.0;
        let [east, north] = sheet.reach(places).map(far);
        let needed = |far: f64, room: f32, free: f64| far / (f64::from(room) - 2.0 * free);
        let [aside, above] = FREE;
        let scale_nm = needed(east, wide, aside).max(needed(north, high, above));
        Some(Self { scale_nm, ..sheet })
    }

    /// How far `places` lie to the east and to the north: the least and the most.
    fn reach(&self, places: &[LatLon]) -> [[f64; 2]; 2] {
        let mut reach = [[0.0_f64; 2]; 2];
        for place in places {
            for ([least, most], to) in reach.iter_mut().zip(self.exact(*place)) {
                *least = least.min(to);
                *most = most.max(to);
            }
        }
        reach
    }

    fn exact(&self, place: LatLon) -> [f64; 2] {
        let far = self.middle.distance_nm(place) / self.scale_nm;
        let course = self.middle.course_deg(place).to_radians();
        [far * libm::sin(course), far * libm::cos(course)]
    }

    fn at(&self, place: LatLon) -> [f32; 2] {
        self.exact(place).map(|to| to as f32)
    }
}

impl Drawn {
    /// The map of `way` with the `asides` that lead to it, each of which has these points and is
    /// drawn with these lines. All of `way` is on it, and what there is room for of the others.
    pub(super) fn new(
        way: &Navigation,
        asides: &[Navigation],
        asked: PreviewAsked,
        (points, lines): (Vec<Vec<PreviewRow>>, Vec<PlanLines>),
    ) -> Option<Self> {
        let window = asked.of.window();
        let ends = way.plan.legs.iter().filter_map(PlanLeg::ends_at);
        let mut places: Vec<LatLon> = ends.map(|point| point.at).collect();
        places.extend(strokes(lines.first()?).flat_map(|(_, places)| places));
        let whole = Sheet::around(&places, window)?;
        let range = asked.range;
        let default_nm = if matches!(asked.of, PreviewOf::Waypoint(_)) {
            whole.scale_nm.max(5.0)
        } else {
            whole.scale_nm
        };
        let range = range.unwrap_or_else(|| MapRange::of_at_least(default_nm));
        let sheet = Sheet {
            scale_nm: range.nautical_miles(),
            ..whole
        };
        let ways = once(way).chain(asides).zip(points.iter().zip(&lines));
        let ways = ways.enumerate();
        let marks = ways.flat_map(|(nth, (way, told))| marks(way, told, &sheet, nth > 0));
        let marks = marks.filter(|mark| is_on(window, [mark.at; 2]));
        let mut marks = once_each(marks).into_iter();
        let lined = lines.iter().enumerate();
        let mut corners = lined.flat_map(|(nth, lines)| {
            let corners = corners(lines, &sheet, window).into_iter();
            corners.map(move |corner| PreviewCorner {
                is_aside: nth > 0,
                ..corner
            })
        });
        let map = PreviewMap {
            range,
            marks: array::from_fn(|_| marks.next()),
            corners: array::from_fn(|_| corners.next()),
            aircraft: None,
        };
        Some(Self {
            of: asked.of,
            range: asked.range,
            points,
            lines,
            sheet,
            map,
        })
    }

    /// The points of the ways that were not chosen change only with their lines.
    pub(super) fn fits(
        &self,
        asked: PreviewAsked,
        rows: &[PreviewRow],
        lines: &[PlanLines],
    ) -> bool {
        self.of == asked.of
            && self.range == asked.range
            && self.points.first().is_some_and(|points| points == rows)
            && self.lines.len() == lines.len()
            && self
                .lines
                .iter()
                .zip(lines)
                .all(|(own, now)| own.are_still(now))
    }

    /// The map with the aircraft. The figures of an airway and of procedures have none on it.
    pub(super) fn with(&self, here: Option<Here>) -> PreviewMap {
        let is_plan = matches!(
            self.of,
            PreviewOf::Plan | PreviewOf::Stored(_) | PreviewOf::Waypoint(_)
        );
        let here = here.filter(|_| is_plan);
        PreviewMap {
            aircraft: here.map(|Here { at, track_deg }| {
                let track = track_deg.and_then(|deg| Direction::new(wrap_360(deg)).ok());
                (self.sheet.at(at), track)
            }),
            ..self.map
        }
    }
}

/// These without those that are there already: a point that is passed twice, such as that of a hold
/// before an approach and after it, has one sign and one name.
fn once_each(marks: impl Iterator<Item = PreviewMark>) -> Vec<PreviewMark> {
    let mut each: Vec<PreviewMark> = Vec::new();
    for mark in marks {
        let is_it =
            |other: &PreviewMark| other.at == mark.at && other.point.ident == mark.point.ident;
        if !each.iter().any(is_it) {
            each.push(mark);
        }
    }
    each
}

/// The points of `way`, which has these rows and lines: the one that is flown to, its ends and
/// then the others. One that was not chosen `is_aside`, and its last point is on the one that was.
fn marks(
    way: &Navigation,
    (rows, lines): (&Vec<PreviewRow>, &PlanLines),
    sheet: &Sheet,
    is_aside: bool,
) -> Vec<PreviewMark> {
    let last = way.plan.legs.len().saturating_sub(1);
    let legs = way.plan.legs.iter().zip(rows.iter().copied()).enumerate();
    let is_shared = |place| is_aside && place == last;
    let waypoints = legs.filter(|(place, (leg, _))| !leg.is_hold() && !is_shared(*place));
    let mut marks: Vec<(bool, PreviewMark)> = waypoints
        .filter_map(|(place, (leg, point))| {
            let at = sheet.at(end(leg, place, lines)?);
            let is_end = place == 0 || place == last;
            let mark = PreviewMark {
                at,
                point,
                is_aside,
            };
            Some((is_end, mark))
        })
        .collect();
    marks.sort_by_key(|(is_end, mark)| Reverse((mark.point.is_active, *is_end)));
    marks.into_iter().map(|(_, mark)| mark).collect()
}

/// Where the `leg` at `place` ends: at its point, or, if it climbs to an altitude, where its line
/// does (fig. 6-6 and 6-20).
fn end(leg: &PlanLeg, place: usize, lines: &PlanLines) -> Option<LatLon> {
    if matches!(leg.leg().end(), End::Altitude(_)) {
        let mut lines = lines.iter();
        let line = lines.find(|line| line.index == Some(place))?;
        return line.before_end(0.0).map(|end| end.at);
    }
    leg.ends_at().map(|point| point.at)
}

/// The places along everything that is drawn, what is flown now first, and whether it is that.
fn strokes(lines: &PlanLines) -> impl Iterator<Item = (bool, Vec<LatLon>)> + '_ {
    let of = |is_active: bool| {
        let strokes = lines.iter().flat_map(|line| &line.strokes);
        let strokes = strokes.filter(move |stroke| (stroke.phase == Phase::Active) == is_active);
        strokes.map(move |stroke| {
            let begin = stroke.pieces.first().map(Segment::start);
            let rest = stroke.pieces.iter().flat_map(bends);
            (is_active, begin.into_iter().chain(rest).collect())
        })
    };
    of(true).chain(of(false))
}

/// The corners of `piece` behind its beginning.
fn bends(piece: &Segment) -> impl Iterator<Item = LatLon> + '_ {
    let parts = match piece {
        Segment::Line { length_nm, .. } => length_nm / STRAIGHT_NM,
        Segment::Arc { sweep_deg, .. } => sweep_deg.abs() / BEND_DEG,
    };
    let parts = libm::ceil(parts).clamp(1.0, 48.0);
    (1..=parts as u32).map(move |nth| piece.place(piece.length_nm() * f64::from(nth) / parts))
}

/// What of the lines can be seen. When there are more than the unit has room for, the last are
/// missing.
fn corners(lines: &PlanLines, sheet: &Sheet, window: [f32; 2]) -> Vec<PreviewCorner> {
    let mut corners = Vec::new();
    for (is_active, places) in strokes(lines) {
        let mut kept: Vec<[f32; 2]> = Vec::new();
        for at in places.iter().map(|place| sheet.at(*place)) {
            // The last corner stays, so that the line ends where the next one begins.
            let is_close = |before: &[f32; 2]| apart(*before, at) < CLOSE;
            if kept.len() > 1 && kept.last().is_some_and(is_close) {
                kept.pop();
            }
            kept.push(at);
        }
        let mut begins = true;
        for (from, to) in kept.iter().zip(kept.iter().skip(1)) {
            if !is_on(window, [*from, *to]) {
                begins = true;
                continue;
            }
            let corner = |at: [f32; 2], begins| PreviewCorner {
                at,
                begins,
                is_active,
                is_aside: false,
            };
            if begins {
                corners.push(corner(*from, true));
            }
            corners.push(corner(*to, false));
            begins = false;
        }
    }
    corners
}

fn apart([x, y]: [f32; 2], [a, b]: [f32; 2]) -> f32 {
    libm::hypotf(x - a, y - b)
}

/// Whether anything between two places can lie on a map that is so wide and high.
fn is_on(window: [f32; 2], [from, to]: [[f32; 2]; 2]) -> bool {
    let sides = window.into_iter().zip(from.into_iter().zip(to));
    let mut sides = sides.map(|(side, (from, to))| {
        let half = side / 2.0;
        from.min(to) <= half && from.max(to) >= -half
    });
    sides.all(|is_on| is_on)
}
