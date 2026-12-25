//! The signs of obstacles. A map can have ten thousand of them, so they are made of a few
//! convex pieces: strokes with round ends would cost eight times as much.

use std::f32::consts::{FRAC_PI_3, FRAC_PI_4, PI};

use sim_glass::{Canvas, Point, Rect, Rgba8, polar, pt};

use sim3x_avionics::navdata::Obstacle;

use super::super::super::super::symbols::{EDGE_PX, edge_colour};

/// Obstacles higher than this above the ground have the tall sign, feet.
const TALL_FT: f64 = 1_000.0;
/// How wide the two sides of a sign are, pixels.
pub(super) const LINE_PX: f32 = 2.4;

/// Whether two obstacles have the same sign.
pub(super) fn is_same(one: &Obstacle, other: &Obstacle) -> bool {
    let of = |obstacle: &Obstacle| (obstacle.height_ft > TALL_FT, obstacle.lighted);
    of(one) == of(other)
}

/// The outline of a symbol and what is dark between its feet, from its foot: page 219 of the
/// pilot's guide has them pixel by pixel.
type Shape = (&'static [[f32; 2]], [[f32; 2]; 3]);

const TENT: Shape = (
    &[
        [-1.2, -11.8],
        [1.2, -11.8],
        [7.2, -1.2],
        [6.4, -0.3],
        [-6.4, -0.3],
        [-7.2, -1.2],
    ],
    [[0.0, -7.6], [4.6, -0.2], [-4.6, -0.2]],
);
const MAST: Shape = (
    &[
        [-2.0, -20.5],
        [2.0, -20.5],
        [2.0, -11.0],
        [8.2, -1.2],
        [7.4, -0.4],
        [-7.4, -0.4],
        [-8.2, -1.2],
        [-2.0, -11.0],
    ],
    [[0.0, -6.7], [5.4, -0.3], [-5.4, -0.3]],
);
/// The rays round the top of what is lighted, those of one side: each from its inner to its
/// outer end, with its width. They stand round a point over the foot, `[tent, mast]`.
const RAYS: [([[f32; 2]; 2], f32); 3] = [
    ([[0.0, -2.5], [0.0, -7.5]], 2.0),
    ([[3.8, -2.5], [6.3, -6.0]], 1.7),
    ([[4.0, 0.0], [7.6, 3.0]], 1.4),
];
const RAYS_UP: [f32; 2] = [13.0, 21.0];
/// The dark edge.
const EDGE: f32 = 1.0;
/// How much larger the symbols are on this display than in the table: the one of page 218 is
/// 20 pixels wide, that of the table 16.
const SCALE: f32 = 1.27;

/// How high the symbol of an obstacle is, pixels.
fn height(obstacle: &Obstacle) -> f32 {
    let [low, high] = RAYS_UP;
    let up = if obstacle.height_ft > TALL_FT {
        high
    } else {
        low
    };
    SCALE * if obstacle.lighted { up + 8.5 } else { up }
}

pub(crate) fn plate(foot: Point, obstacle: &Obstacle) -> Rect {
    let half = 9.5 * SCALE;
    let high = height(obstacle) + EDGE_PX;
    Rect::new(foot.x - half, foot.y - high, 2.0 * half, high + 2.0)
}

/// The pieces of a sign round its foot: those of its edge, and those over them.
#[derive(Debug, Default)]
struct Sign {
    edge: Vec<Vec<Point>>,
    lines: Vec<Vec<Point>>,
    dark: Vec<Point>,
    dot: Vec<Point>,
}

/// The signs: of what is low and of what is tall, each without a light and with one.
#[derive(Debug)]
pub(super) struct Signs([[Sign; 2]; 2]);

impl Signs {
    pub(super) fn new() -> Self {
        Self([false, true].map(|tall| [false, true].map(|lighted| Sign::new(tall, lighted))))
    }

    /// Draws the sign of `obstacle` with its foot at `foot`.
    pub(super) fn draw(&self, c: &mut Canvas<'_>, foot: Point, obstacle: &Obstacle, ink: Rgba8) {
        let Self([low, tall]) = self;
        let of = if obstacle.height_ft > TALL_FT {
            tall
        } else {
            low
        };
        let [dark, lighted] = of;
        let sign = if obstacle.lighted { lighted } else { dark };
        let there = |at: &Point| pt(foot.x + at.x, foot.y + at.y);
        let moved = |piece: &[Point]| -> Vec<Point> { piece.iter().map(there).collect() };
        for piece in &sign.edge {
            c.polygon(&moved(piece), edge_colour(ink));
        }
        for piece in &sign.lines {
            c.polygon(&moved(piece), ink);
        }
        c.polygon(&moved(&sign.dark), edge_colour(ink));
        c.polygon(&moved(&sign.dot), ink);
    }
}

impl Sign {
    /// A tent, or a mast when it is `tall`, with rays round its top when it is `lighted`.
    fn new(tall: bool, lighted: bool) -> Self {
        let (outline, dark) = if tall { MAST } else { TENT };
        let place = |[x, y]: [f32; 2]| pt(x * SCALE, y * SCALE);
        let outline: Vec<_> = outline.iter().copied().map(place).collect();
        let mut edge = Vec::new();
        let mut lines = Vec::new();
        let [low, high] = RAYS_UP;
        let up = if tall { high } else { low };
        for (ends, width) in RAYS.iter().filter(|_| lighted) {
            for side in [-1.0, 1.0] {
                if side < 0.0 && matches!(ends, [[0.0, _], _]) {
                    continue;
                }
                let line = ends.map(|[x, y]| place([side * x, y - up]));
                edge.push(stroke(line, (width / 2.0 + EDGE) * SCALE, &[1.0, -1.0]));
                lines.push(stroke(line, width / 2.0 * SCALE, &[0.0]));
            }
        }
        // A single backing polygon keeps the triangle count bounded on crowded maps.
        let border = outline
            .iter()
            .map(|at| {
                let dy = if at.y < -2.0 { -EDGE_PX } else { EDGE_PX };
                pt(at.x + at.x.signum() * EDGE_PX, at.y + dy)
            })
            .collect();
        edge.push(border);
        lines.push(outline);
        let dot = [0.0_f32, 1.0, 2.0, 3.0, 4.0, 5.0];
        let dot = dot
            .map(|corner| polar(pt(0.0, -1.0), 1.7 * SCALE, corner * FRAC_PI_3))
            .to_vec();
        Self {
            edge,
            dot,
            lines,
            dark: dark.map(place).to_vec(),
        }
    }
}

/// A stroke `half` a width to either side of the line between `from` and `to`. A round end
/// has its corners at these eighths of a turn from the way of the stroke.
fn stroke([from, to]: [Point; 2], half: f32, round: &[f32]) -> Vec<Point> {
    let along = (to.x - from.x).atan2(from.y - to.y);
    let end = |at: Point, along: f32, round: &[f32]| {
        let corners = [2.0].into_iter().chain(round.iter().copied()).chain([-2.0]);
        let corners = corners.map(|step| polar(at, half, along + step * FRAC_PI_4));
        corners.collect::<Vec<Point>>()
    };
    let mut points = end(to, along, round);
    points.extend(end(from, along + PI, round));
    points
}
