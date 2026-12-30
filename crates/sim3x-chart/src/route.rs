//! The lines of the flight plan on a map.
//!
//! The leg being flown and the next one are drawn as in the guide of this display. How a
//! hold, a procedure turn, a heading and a missed approach look is told only by the guide of
//! the external navigator, which flies them: those lines keep its proportions among each
//! other.

#[cfg(test)]
mod tests;

use sim_glass::{Canvas, MapProjection, Point, Rgba8, Theme, polar, pt};

use avionics_base::earth::{LatLon, METRES_PER_NM};
use avionics_base::legs::Segment;

use crate::symbols;

/// Width of the leg being flown and of those behind it in the plan, pixels.
pub const LEG_PX: [f32; 2] = [7.0, 3.7];
/// Width of a leg that lies behind the aircraft, and of the missed approach before it is
/// begun.
const THIN_PX: [f32; 2] = [2.3, 1.4];

/// Across a dot and from one to the next, pixels.
const DOTS_PX: [f32; 2] = [4.0, 9.0];
/// The same of a hold that lies behind the aircraft.
const FLOWN_DOTS_PX: [f32; 2] = [2.3, 6.5];
/// Along an arrow and across its base.
pub const ARROW_PX: [f32; 2] = [12.0, 7.2];
/// From one arrow to the next, and along a heading.
const ARROW_STEP_PX: [f32; 2] = [14.3, 32.0];
/// The line beneath the arrows.
const SPINE_PX: f32 = 3.0;

/// A leg that lies behind the aircraft.
pub const FLOWN_GREY: Rgba8 = Rgba8::rgb(190, 194, 188);
/// The dark edge round a dot and an arrow. A whole pixel of a line's edge lies on either side
/// wherever that runs; these are never as long as to need it, and stand too close together
/// for so wide a one.
const MARK_EDGE_PX: f32 = 1.0;

/// Degrees of a bend that are drawn as one straight line.
const ROUND_DEG: f64 = 5.0;

/// How the line of the leg being flown looks, which is magenta on every unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveLeg {
    /// How wide it is, pixels.
    pub width: f32,
    /// How wide its light core is, if it has one, pixels.
    pub core: Option<f32>,
}

impl ActiveLeg {
    /// With a light core, as in the guide of the display.
    pub const CORED: Self = Self {
        width: LEG_PX[0],
        core: Some(3.0),
    };
}

/// What a stroke is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A line.
    Line,
    /// Dots, round a hold that is not flown round now.
    Dots,
    /// Arrows, round a hold, into it, and round a procedure turn.
    Arrows,
    /// Arrows over a line, inbound to the fix of a hold.
    Inbound,
    /// Arrows farther apart, along a heading.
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

/// A part of a leg that is drawn in one way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke<'a> {
    /// What it is made of.
    pub mark: Mark,
    /// How far the flight has come with it.
    pub phase: Phase,
    /// Its pieces, each beginning where the one before it ends.
    pub pieces: &'a [Segment],
}

/// A leg of the plan, lent for one picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Leg<'a> {
    /// What it is drawn with.
    pub strokes: Vec<Stroke<'a>>,
    /// Where it ends, and what stands there, if only the crew ends it.
    pub open_end: Option<(LatLon, &'a str)>,
    /// It is the leg being flown.
    pub is_active: bool,
}

/// The pieces of a stroke as a chain of points on `map`.
fn way(map: &MapProjection, pieces: &[Segment]) -> Vec<Point> {
    let place = |at: LatLon| map.project(at.lat_deg, at.lon_deg);
    let begins = pieces.first().map(|piece| place(piece.start()));
    let ends = pieces.iter().flat_map(|piece| {
        let parts = match piece {
            Segment::Line { .. } => 1,
            Segment::Arc { sweep_deg, .. } => (sweep_deg / ROUND_DEG).ceil().max(1.0) as u32,
        };
        let part_nm = piece.length_nm() / f64::from(parts);
        (1..=parts).map(move |part| place(piece.place(part_nm * f64::from(part))))
    });
    begins.into_iter().chain(ends).collect()
}

/// Across the narrowest turn with room for arrows: the one that lies across its end does not
/// touch those on its two sides, but for their dark edges.
const fn turn_px() -> f32 {
    let [length, base] = ARROW_PX;
    length + base
}

/// A stroke as it lies on the map.
struct Laid {
    mark: Mark,
    phase: Phase,
    way: Vec<Point>,
}

/// The `strokes` of a leg on `map`. Arrows that have no room there become a line: those of a
/// leg that turns too tightly, and those of a part shorter than one of them, which would
/// reach into the parts beside it. No guide shows a hold that is flown round so small.
fn laid<'a>(map: &'a MapProjection, strokes: &'a [Stroke<'a>]) -> impl Iterator<Item = Laid> + 'a {
    let is_arrows = |mark: Mark| matches!(mark, Mark::Arrows | Mark::Inbound);
    let arrowed = strokes.iter().filter(move |stroke| is_arrows(stroke.mark));
    let pieces = arrowed.flat_map(|stroke| stroke.pieces);
    let bends = pieces.filter_map(Segment::radius_nm).map(f64::abs);
    // Without a bend the arrows have only each other before and behind them.
    let tightest_nm = bends.fold(f64::INFINITY, f64::min);
    let across_px = 2.0 * tightest_nm * METRES_PER_NM / map.metres_per_pixel();
    let is_tight = across_px < f64::from(turn_px());
    let [step, _] = ARROW_STEP_PX;
    strokes.iter().map(move |stroke| {
        let way = way(map, stroke.pieces);
        let has_room = !is_tight && lengths(&way).sum::<f32>() >= step;
        let mark = if is_arrows(stroke.mark) && !has_room {
            Mark::Line
        } else {
            stroke.mark
        };
        Laid {
            mark,
            phase: stroke.phase,
            way,
        }
    })
}

/// The places on a chain of points where the marks of a stroke stand, with the direction
/// there, radians clockwise from straight up.
struct Along<'a> {
    way: &'a [Point],
    step: f32,
    /// From the beginning of the chain to the first mark.
    first: f32,
}

impl<'a> Along<'a> {
    /// About `step` apart, with as much room at both ends together as between them: a chain
    /// that comes back to its beginning has no gap there.
    fn even(way: &'a [Point], step: f32) -> Self {
        Self::spread(way, step, f32::round)
    }

    /// The same, but never nearer than `step`, so that none of the marks reaches over an end.
    fn inside(way: &'a [Point], step: f32) -> Self {
        Self::spread(way, step, f32::floor)
    }

    fn spread(way: &'a [Point], step: f32, whole_steps: fn(f32) -> f32) -> Self {
        let whole: f32 = lengths(way).sum();
        let step = whole / whole_steps(whole / step).max(1.0);
        let first = step / 2.0;
        Self { way, step, first }
    }

    /// `step` apart from the beginning on, wherever the chain ends.
    fn from_begin(way: &'a [Point], step: f32) -> Self {
        let first = step / 2.0;
        Self { way, step, first }
    }

    /// Calls `mark` for each place that `is_seen`.
    fn each(&self, is_seen: impl Fn(Point) -> bool, mut mark: impl FnMut(Point, f32)) {
        if self.step < 1.0 {
            return;
        }
        let mut left = self.first;
        for (ends, length) in self.way.windows(2).zip(lengths(self.way)) {
            let [from, to] = ends else { continue };
            while left < length {
                let part = left / length;
                let at = pt(
                    from.x + (to.x - from.x) * part,
                    from.y + (to.y - from.y) * part,
                );
                if is_seen(at) {
                    mark(at, (to.x - from.x).atan2(from.y - to.y));
                }
                left += self.step;
            }
            left -= length;
        }
    }
}

fn lengths(way: &[Point]) -> impl Iterator<Item = f32> + '_ {
    let ends = way.iter().zip(way.iter().skip(1));
    ends.map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
}

/// The strokes of one map.
struct Strokes<'c, 'b> {
    c: &'c mut Canvas<'b>,
    map: MapProjection,
    active: ActiveLeg,
}

impl Strokes<'_, '_> {
    fn colour(phase: Phase) -> Rgba8 {
        match phase {
            Phase::Active => Theme::MAGENTA,
            Phase::Ahead | Phase::Missed => Theme::WHITE,
            Phase::Flown => FLOWN_GREY,
        }
    }

    fn width(&self, phase: Phase) -> f32 {
        let ([_, ahead], [flown, missed]) = (LEG_PX, THIN_PX);
        match phase {
            Phase::Active => self.active.width,
            Phase::Ahead => ahead,
            Phase::Flown => flown,
            Phase::Missed => missed,
        }
    }

    /// The dark edge of a line, by which it shows on every ground.
    fn edge(&mut self, stroke: &Laid) {
        if stroke.mark == Mark::Line {
            let (width, colour) = (self.width(stroke.phase), Self::colour(stroke.phase));
            symbols::edge(self.c, &stroke.way, width, colour);
        }
    }

    fn put(&mut self, stroke: &Laid) {
        let way = &stroke.way;
        let colour = Self::colour(stroke.phase);
        let [step, wide_step] = ARROW_STEP_PX;
        match stroke.mark {
            Mark::Line => self.line(way, stroke.phase),
            Mark::Dots => {
                let is_flown = stroke.phase == Phase::Flown;
                let [across, step] = if is_flown { FLOWN_DOTS_PX } else { DOTS_PX };
                self.dots(&Along::even(way, step), across / 2.0, colour);
            }
            Mark::Arrows | Mark::Inbound => {
                let is_line = stroke.mark == Mark::Inbound;
                let beneath = if is_line {
                    darker(colour)
                } else {
                    Theme::BLACK
                };
                self.c.path(way, SPINE_PX, beneath);
                self.arrows(&Along::inside(way, step), colour);
            }
            Mark::Heading => self.arrows(&Along::from_begin(way, wide_step), colour),
        }
    }

    fn line(&mut self, way: &[Point], phase: Phase) {
        self.c.path(way, self.width(phase), Self::colour(phase));
        let core = self.active.core.filter(|_| phase == Phase::Active);
        if let Some(width) = core {
            let light = Theme::with_alpha(Theme::WHITE, 235);
            self.c.path(way, width, light);
        }
    }

    fn dots(&mut self, along: &Along<'_>, radius: f32, colour: Rgba8) {
        let window = self.map.rect.inset(-radius);
        let c = &mut *self.c;
        along.each(
            |at| window.contains(at),
            |at, _| {
                c.disc(at, radius + MARK_EDGE_PX, Theme::BLACK);
                c.disc(at, radius, colour);
            },
        );
    }

    fn arrows(&mut self, along: &Along<'_>, colour: Rgba8) {
        let [length, base] = ARROW_PX;
        let window = self.map.rect.inset(-length);
        let c = &mut *self.c;
        along.each(
            |at| window.contains(at),
            |at, angle| {
                let tail = polar(at, -length / 2.0, angle);
                let side = |across: f32| polar(tail, across, angle + std::f32::consts::FRAC_PI_2);
                let corners = [
                    polar(at, length / 2.0, angle),
                    side(base / 2.0),
                    side(-base / 2.0),
                ];
                c.outline(&corners, 2.0 * MARK_EDGE_PX, Theme::BLACK);
                c.polygon(&corners, colour);
            },
        );
    }
}

/// The line beneath the arrows on the way inbound.
fn darker(colour: Rgba8) -> Rgba8 {
    let part = |of: u8| (f32::from(of) * 0.7) as u8;
    Rgba8::rgb(part(colour.r), part(colour.g), part(colour.b))
}

/// The lines of the plan, the leg being flown over the others. The places where only the crew
/// ends a leg, with what stands there and whether that leg is flown.
pub(super) fn route<'a>(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    (legs, active): (&[Leg<'a>], ActiveLeg),
) -> Vec<(Point, &'a str, bool)> {
    let strokes = legs.iter().flat_map(|leg| laid(map, &leg.strokes));
    let strokes: Vec<Laid> = strokes.collect();
    let mut on = Strokes {
        c,
        map: *map,
        active,
    };
    for phase in [Phase::Flown, Phase::Missed, Phase::Ahead, Phase::Active] {
        let of_phase = || strokes.iter().filter(|stroke| stroke.phase == phase);
        // The edge of one must not cross the end of the next.
        for stroke in of_phase() {
            on.edge(stroke);
        }
        for stroke in of_phase() {
            on.put(stroke);
        }
    }
    let plates = legs.iter().filter_map(|leg| {
        let (end, plate) = leg.open_end?;
        let at = map.project(end.lat_deg, end.lon_deg);
        Some((at, plate, leg.is_active))
    });
    plates.collect()
}
