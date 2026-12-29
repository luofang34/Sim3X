//! What the navigator shows of a way before it is flown: its points and a map with its line
//! (190-01004-03 Rev. P, sec. 4.2.2 and 4.3.9.1).

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::array;
use core::cmp::Reverse;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::legs::Segment;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::fms::{Navigation, Phase, PlanLeg, PlanLines};
use sim3x_lines::Direction;
use sim3x_navigator::{
    MapRange, PointName, Preview, PreviewAsked, PreviewCorner, PreviewMap, PreviewMark, PreviewOf,
    PreviewRow,
};

use crate::Stack;
use crate::plan::{course, ident_at, row_kind};
use crate::stations::{Here, Stations};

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

impl Stations {
    /// The [picture](sim3x_navigator::Navigator::preview) that the navigator in `stack` shows,
    /// whose plan is that of `suite`.
    pub fn preview(&mut self, stack: &Stack, suite: &Suite, db: &dyn NavDb) -> Option<Preview> {
        let own = stack.navigator.as_ref()?;
        let unit = &own.main.unit;
        let asked = unit.preview()?;
        let way = match asked.of {
            PreviewOf::Plan => &suite.fms.navigator.flown,
            PreviewOf::Stored(number) => {
                let plan = own.stored.plans().plan(number).ok()?;
                let is_it = |way: &Navigation| way.plan == *plan;
                if !matches!(&self.way, Some((of, way)) if *of == asked.of && is_it(way)) {
                    // Its lines are those of the unit that would fly it, round holds and arcs.
                    let mut way = suite.fms.navigator.flown.emptied();
                    way.plan = plan.clone();
                    self.way = Some((asked.of, way));
                }
                let way = &mut self.way.as_mut()?.1;
                suite.keep_lines_along(way);
                way
            }
            PreviewOf::Airway {
                airway,
                entry,
                exit,
            } => {
                if !matches!(&self.way, Some((of, _)) if *of == asked.of) {
                    let ends = [entry.ident.as_str(), exit.as_str()];
                    self.way = Some((asked.of, along(airway.as_str(), ends, db)));
                }
                let way = &mut self.way.as_mut()?.1;
                suite.keep_lines_along(way);
                way
            }
        };
        let rows: Vec<PreviewRow> = rows(way, suite).collect();
        let mut wanted = rows.iter().skip(asked.from).copied();
        let shown = array::from_fn(|_| wanted.next());
        let count = rows.len();
        let lines = suite.lines_along(way);
        let kept = self.map.0.as_ref();
        if !kept.is_some_and(|kept| kept.fits(asked, &rows, &lines)) {
            let drawn = Drawn::new(way, asked, rows, lines);
            self.map = KeptMap(drawn.map(Arc::new));
        }
        Some(Preview {
            of: asked.of,
            count,
            from: asked.from,
            rows: shown,
            map: self.map.0.as_ref()?.with(Here::of(unit)),
        })
    }
}

/// The way along `airway` between its points `ends`.
fn along(airway: &str, [entry, exit]: [&str; 2], db: &dyn NavDb) -> Navigation {
    let mut way = Navigation::default();
    let points = db.airway(airway, entry, exit).into_iter();
    way.plan.legs = points.map(PlanLeg::to).collect();
    way
}

fn rows<'a>(way: &'a Navigation, suite: &'a Suite) -> impl Iterator<Item = PreviewRow> + 'a {
    let active = way.active_index();
    let legs = way.plan.legs.iter().enumerate();
    legs.map(move |(place, leg)| PreviewRow {
        ident: ident_at(&way.plan, place, suite).unwrap_or(PointName::EMPTY),
        kind: row_kind(leg),
        course: course(leg),
        is_active: active == Some(place),
    })
}

/// The map that was drawn last. It is nothing that the databases told: without it, it is drawn
/// again and is the same.
#[derive(Debug, Clone, Default)]
pub(crate) struct KeptMap(Option<Arc<Drawn>>);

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
struct Drawn {
    of: PreviewOf,
    range: Option<MapRange>,
    rows: Vec<PreviewRow>,
    lines: PlanLines,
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
    /// The map of `way`, which has these rows and is drawn with these lines.
    fn new(
        way: &Navigation,
        asked: PreviewAsked,
        rows: Vec<PreviewRow>,
        lines: PlanLines,
    ) -> Option<Self> {
        let window = asked.of.window();
        let ends = way.plan.legs.iter().filter_map(PlanLeg::ends_at);
        let mut places: Vec<LatLon> = ends.map(|point| point.at).collect();
        places.extend(strokes(&lines).flat_map(|(_, places)| places));
        let whole = Sheet::around(&places, window)?;
        let range = asked.range;
        let range = range.unwrap_or_else(|| MapRange::of_at_least(whole.scale_nm));
        let sheet = Sheet {
            scale_nm: range.nautical_miles(),
            ..whole
        };
        let mut marks = marks(way, &rows, &sheet)
            .into_iter()
            .filter(|mark| is_on(window, [mark.at; 2]));
        let mut corners = corners(&lines, &sheet, window).into_iter();
        let map = PreviewMap {
            range,
            marks: array::from_fn(|_| marks.next()),
            corners: array::from_fn(|_| corners.next()),
            aircraft: None,
        };
        Some(Self {
            of: asked.of,
            range: asked.range,
            rows,
            lines,
            sheet,
            map,
        })
    }

    fn fits(&self, asked: PreviewAsked, rows: &[PreviewRow], lines: &PlanLines) -> bool {
        self.of == asked.of
            && self.range == asked.range
            && self.rows == rows
            && self.lines.are_still(lines)
    }

    /// The map with the aircraft. The figure of an airway has none on it.
    fn with(&self, here: Option<Here>) -> PreviewMap {
        let here = here.filter(|_| !matches!(self.of, PreviewOf::Airway { .. }));
        PreviewMap {
            aircraft: here.map(|Here { at, track_deg }| {
                let track = track_deg.and_then(|deg| Direction::new(wrap_360(deg)).ok());
                (self.sheet.at(at), track)
            }),
            ..self.map
        }
    }
}

/// The points of `way`: the one that is flown to, its ends and then the others.
fn marks(way: &Navigation, rows: &[PreviewRow], sheet: &Sheet) -> Vec<PreviewMark> {
    let last = way.plan.legs.len().saturating_sub(1);
    let legs = way.plan.legs.iter().zip(rows.iter().copied()).enumerate();
    let waypoints = legs.filter(|(_, (leg, _))| !leg.is_hold());
    let mut marks: Vec<(bool, PreviewMark)> = waypoints
        .filter_map(|(place, (leg, point))| {
            let at = sheet.at(leg.ends_at()?.at);
            let is_end = place == 0 || place == last;
            Some((is_end, PreviewMark { at, point }))
        })
        .collect();
    marks.sort_by_key(|(is_end, mark)| Reverse((mark.point.is_active, *is_end)));
    marks.into_iter().map(|(_, mark)| mark).collect()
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
