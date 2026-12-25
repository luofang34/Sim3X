//! The lines of the flight plan on a map.
//!
//! The leg being flown and the next one are drawn as in the guide of this display. How a
//! hold, a procedure turn, a heading and a missed approach look is told only by the guide of
//! the external navigator, which flies them: those lines keep its proportions among each
//! other.

use sim_glass::{Canvas, MapProjection, Point, Rgba8, Theme, polar, pt};

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::legs::Segment;
use sim3x_avionics::suite::fms::{Mark, Phase, Stroke};

use super::super::super::View;
use super::super::super::symbols;

/// Width of the leg being flown and of those behind it in the plan, pixels.
pub(crate) const LEG_PX: [f32; 2] = [7.0, 3.7];
/// Width of a leg that lies behind the aircraft, and of the missed approach before it is
/// begun.
const THIN_PX: [f32; 2] = [2.3, 1.4];
/// The light core of the leg being flown.
const CORE_PX: f32 = 3.0;

/// Across a dot and from one to the next, pixels.
const DOTS_PX: [f32; 2] = [4.0, 9.0];
/// The same of a hold that lies behind the aircraft.
const FLOWN_DOTS_PX: [f32; 2] = [2.3, 6.5];
/// Along an arrow and across its base.
pub(crate) const ARROW_PX: [f32; 2] = [12.0, 7.2];
/// From one arrow to the next, and along a heading.
const ARROW_STEP_PX: [f32; 2] = [14.3, 32.0];
/// The line beneath the arrows.
const SPINE_PX: f32 = 3.0;

/// A leg that lies behind the aircraft.
pub(crate) const FLOWN_GREY: Rgba8 = Rgba8::rgb(190, 194, 188);
/// The dark edge round a dot and an arrow. A whole pixel of a line's edge lies on either side
/// wherever that runs; these are never as long as to need it, and stand too close together
/// for so wide a one.
const MARK_EDGE_PX: f32 = 1.0;

/// Degrees of a bend that are drawn as one straight line.
const ROUND_DEG: f64 = 5.0;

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

/// The places on a chain of points where the marks of a stroke stand, with the direction
/// there, radians clockwise from straight up.
struct Along<'a> {
    way: &'a [Point],
    step: f32,
    /// From the beginning of the chain to the first mark.
    first: f32,
}

impl<'a> Along<'a> {
    /// About `step` apart, with as much room at both ends as between them: a chain that comes
    /// back to its beginning has no gap there.
    fn even(way: &'a [Point], step: f32) -> Self {
        let whole: f32 = lengths(way).sum();
        let step = whole / (whole / step).round().max(1.0);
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
}

impl Strokes<'_, '_> {
    fn colour(phase: Phase) -> Rgba8 {
        match phase {
            Phase::Active => Theme::MAGENTA,
            Phase::Ahead | Phase::Missed => Theme::WHITE,
            Phase::Flown => FLOWN_GREY,
        }
    }

    fn width(phase: Phase) -> f32 {
        let ([active, ahead], [flown, missed]) = (LEG_PX, THIN_PX);
        match phase {
            Phase::Active => active,
            Phase::Ahead => ahead,
            Phase::Flown => flown,
            Phase::Missed => missed,
        }
    }

    /// The dark edge of a line, by which it shows on every ground.
    fn edge(&mut self, stroke: &Stroke) {
        if stroke.mark == Mark::Line {
            let way = way(&self.map, &stroke.pieces);
            let (width, colour) = (Self::width(stroke.phase), Self::colour(stroke.phase));
            symbols::edge(self.c, &way, width, colour);
        }
    }

    fn put(&mut self, stroke: &Stroke) {
        let way = way(&self.map, &stroke.pieces);
        let colour = Self::colour(stroke.phase);
        let [step, wide_step] = ARROW_STEP_PX;
        match stroke.mark {
            Mark::Line => self.line(&way, stroke.phase),
            Mark::Dots => {
                let is_flown = stroke.phase == Phase::Flown;
                let [across, step] = if is_flown { FLOWN_DOTS_PX } else { DOTS_PX };
                self.dots(&Along::even(&way, step), across / 2.0, colour);
            }
            Mark::Arrows | Mark::Inbound => {
                let is_line = stroke.mark == Mark::Inbound;
                let beneath = if is_line {
                    darker(colour)
                } else {
                    Theme::BLACK
                };
                self.c.path(&way, SPINE_PX, beneath);
                self.arrows(&Along::even(&way, step), colour);
            }
            Mark::Heading => self.arrows(&Along::from_begin(&way, wide_step), colour),
        }
    }

    fn line(&mut self, way: &[Point], phase: Phase) {
        self.c.path(way, Self::width(phase), Self::colour(phase));
        if phase == Phase::Active {
            let core = Theme::with_alpha(Theme::WHITE, 235);
            self.c.path(way, CORE_PX, core);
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
pub(super) fn route(
    c: &mut Canvas<'_>,
    view: &View<'_>,
    map: &MapProjection,
) -> Vec<(Point, &'static str, bool)> {
    let lines = view.suite.plan_lines();
    let strokes: Vec<&Stroke> = lines.iter().flat_map(|line| &line.strokes).collect();
    let mut on = Strokes { c, map: *map };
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
    let plates = lines.iter().filter_map(|line| {
        let end = line.pieces.last()?.end();
        let at = map.project(end.lat_deg, end.lon_deg);
        Some((at, line.plate?, line.is_active))
    });
    plates.collect()
}
