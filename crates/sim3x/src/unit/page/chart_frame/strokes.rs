//! Lines that mean something by their pattern: dashes, blocks and teeth.
//!
//! A pattern runs on through the corners of its line. An outline has hundreds of short
//! sides, and one that began anew at each of them would be drawn solid.

use sim_glass::{Canvas, Point, Rect, Rgba8, pt};

/// Points of one chain of teeth, fewer than a scene's longest line.
const CHAIN_POINTS: usize = 480;

/// A pattern along a line, pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pattern {
    /// Length of what is drawn.
    pub(crate) mark: f32,
    /// From the start of one mark to the start of the next.
    pub(crate) step: f32,
}

impl Pattern {
    /// Dashes, as most dashed lines have them.
    pub(crate) const DASHES: Self = Self {
        mark: 9.0,
        step: 16.2,
    };
    /// Those of the ring round where the reserve of fuel is left.
    pub(crate) const RESERVE: Self = Self {
        mark: 4.0,
        step: 9.0,
    };
    /// Dots.
    pub(crate) const DOTS: Self = Self {
        mark: 3.6,
        step: 6.6,
    };
}

/// A side of a line: where it starts, its direction, its length and how far along the
/// line it starts.
#[derive(Debug, Clone, Copy)]
struct Side {
    from: Point,
    along: [f32; 2],
    length: f32,
    gone: f32,
}

impl Side {
    fn at(&self, distance: f32) -> Point {
        let [x, y] = self.along;
        let on = distance - self.gone;
        pt(self.from.x + x * on, self.from.y + y * on)
    }

    /// The part of it in `window`, as distances along the whole line. A ring of the
    /// aircraft's reach may be far larger than the screen.
    fn seen(&self, window: Rect) -> Option<[f32; 2]> {
        let [x, y] = self.along;
        let span = [x * self.length, y * self.length];
        let shares = seen(self.from, span, window)?;
        Some(shares.map(|share| self.gone + share * self.length))
    }
}

fn sides(points: &[Point]) -> impl Iterator<Item = Side> + '_ {
    let pairs = points.iter().zip(points.iter().skip(1));
    pairs
        .scan(0.0_f32, |gone, (a, b)| {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let length = dx.hypot(dy);
            let side = Side {
                from: *a,
                along: [dx / length, dy / length],
                length,
                gone: *gone,
            };
            *gone += length;
            Some(side)
        })
        .filter(|side| side.length > 0.0)
}

/// Distance inside the viewport, so distant endpoints cannot exhaust the mark budget.
pub(crate) fn visible_length(window: Rect, points: &[Point]) -> f32 {
    sides(points)
        .filter_map(|side| side.seen(window))
        .map(|[start, end]| end - start)
        .sum()
}

/// The middle of what shows in `window` of a chain of lines, if any of it does.
pub(crate) fn visible_middle(window: Rect, points: &[Point]) -> Option<Point> {
    let mut left = visible_length(window, points) / 2.0;
    let seen = sides(points).filter_map(|side| Some((side, side.seen(window)?)));
    for (side, [enters, leaves]) in seen {
        if left <= leaves - enters {
            return Some(side.at(enters + left));
        }
        left -= leaves - enters;
    }
    None
}

/// Draws what shows in `window` of a chain of lines in `pattern`. A line's ends stand out by
/// half its width, which a mark leaves room for.
pub(crate) fn patterned(
    c: &mut Canvas<'_>,
    window: Rect,
    points: &[Point],
    pattern: Pattern,
    width: f32,
    colour: Rgba8,
) {
    let Pattern { mark, step } = pattern;
    for side in sides(points) {
        let Some([enters, leaves]) = side.seen(window) else {
            continue;
        };
        let first = (enters / step).floor() as u32;
        let last = (leaves / step).ceil() as u32;
        for number in first..last {
            let start = number as f32 * step + width / 2.0;
            let end = start + (mark - width).max(0.1);
            let (from, to) = (start.max(enters), end.min(leaves));
            if from < to {
                c.line(side.at(from), side.at(to), width, colour);
            }
        }
    }
}

/// Draws what shows in `window` of the closed line `outline`, with teeth on its inner side.
pub(crate) fn toothed(
    c: &mut Canvas<'_>,
    window: Rect,
    outline: &[Point],
    width: f32,
    colour: Rgba8,
) {
    const APART: f32 = 7.0;
    const TOOTH: f32 = 5.0;
    let inward = if clockwise(outline) { TOOTH } else { -TOOTH };
    let mut chain: Vec<Point> = Vec::new();
    for side in sides(outline) {
        let Some([enters, leaves]) = side.seen(window) else {
            c.path(&std::mem::take(&mut chain), width, colour);
            continue;
        };
        let [x, y] = side.along;
        chain.push(side.at(enters));
        let first = (enters / APART).ceil() as u32;
        let last = (leaves / APART).floor() as u32;
        for number in first..=last {
            let foot = side.at(number as f32 * APART);
            let tip = pt(foot.x - y * inward, foot.y + x * inward);
            chain.extend([foot, tip, foot]);
            if chain.len() > CHAIN_POINTS {
                c.path(&std::mem::take(&mut chain), width, colour);
                chain.push(foot);
            }
        }
        chain.push(side.at(leaves));
    }
    c.path(&chain, width, colour);
}

/// From one upturned T to the next, pixels.
pub(crate) const TEES_PX: f32 = 9.0;

/// Draws what shows in `window` of the closed line `outline` as separate upturned T: the bar of
/// each lies on the line, and its stem points to the inner side.
pub(crate) fn tees(c: &mut Canvas<'_>, window: Rect, outline: &[Point], width: f32, colour: Rgba8) {
    const HALF_BAR: f32 = 2.2;
    const STEM: f32 = 5.0;
    let inward = if clockwise(outline) { STEM } else { -STEM };
    for side in sides(outline) {
        let Some([enters, leaves]) = side.seen(window) else {
            continue;
        };
        let [x, y] = side.along;
        let first = (enters / TEES_PX).ceil() as u32;
        let last = (leaves / TEES_PX).floor() as u32;
        for number in first..=last {
            let along = number as f32 * TEES_PX;
            let foot = side.at(along);
            let bar = [-HALF_BAR, HALF_BAR].map(|off| side.at(along + off));
            c.path(&bar, width, colour);
            let tip = pt(foot.x - y * inward, foot.y + x * inward);
            c.line(foot, tip, width, colour);
        }
    }
}

/// Marks that stand across a line side by side, pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Across {
    /// Width of one, along the line.
    pub(crate) wide: f32,
    /// How far it is drawn to either side of the line; its ends stand out by half its width.
    pub(crate) half: f32,
    /// From the middle of one to the middle of the next.
    pub(crate) step: f32,
}

impl Across {
    /// Separate blocks.
    pub(crate) const BLOCKS: Self = Self {
        wide: 3.0,
        half: 1.8,
        step: 6.5,
    };
    /// Fine ticks, four times as far apart as they are wide.
    pub(crate) const TICKS: Self = Self {
        wide: 1.5,
        half: 2.5,
        step: 6.0,
    };

    /// The same with an edge of `edge` all round each.
    pub(crate) const fn edged(self, edge: f32) -> Self {
        Self {
            wide: self.wide + 2.0 * edge,
            ..self
        }
    }
}

/// Draws what shows in `window` of a chain of lines as `marks` that stand across it.
pub(crate) fn across(
    c: &mut Canvas<'_>,
    window: Rect,
    points: &[Point],
    marks: Across,
    colour: Rgba8,
) {
    let Across { wide, half, step } = marks;
    for side in sides(points) {
        let Some([enters, leaves]) = side.seen(window) else {
            continue;
        };
        let [x, y] = side.along;
        let first = (enters / step).ceil() as u32;
        let last = (leaves / step).floor() as u32;
        for number in first..=last {
            let at = side.at(number as f32 * step);
            let end = |half: f32| pt(at.x - y * half, at.y + x * half);
            c.line(end(half), end(-half), wide, colour);
        }
    }
}

/// Whether a closed line runs clockwise on the screen, where y grows downward.
fn clockwise(outline: &[Point]) -> bool {
    let next = outline.iter().cycle().skip(1);
    let doubled: f32 = outline
        .iter()
        .zip(next)
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum();
    doubled > 0.0
}

/// Which part of the line from `a` along `along` lies in `rect`, as shares of its length.
fn seen(a: Point, along: [f32; 2], rect: Rect) -> Option<[f32; 2]> {
    let [dx, dy] = along;
    let sides = [
        (-dx, a.x - rect.x),
        (dx, rect.right() - a.x),
        (-dy, a.y - rect.y),
        (dy, rect.bottom() - a.y),
    ];
    let (mut enters, mut leaves) = (0.0_f32, 1.0_f32);
    for (towards, room) in sides {
        if towards == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if towards < 0.0 {
            enters = enters.max(room / towards);
        } else {
            leaves = leaves.min(room / towards);
        }
    }
    (enters < leaves).then_some([enters, leaves])
}

#[cfg(test)]
mod tests;
