//! A letter grown by the same distance all round, in few straight pieces.
//!
//! The tessellator cuts a glyph at the height of every one of its points, so what a rim
//! costs in each picture is the number of heights its points have. They are chosen here:
//! where the shape falls apart or joins, and between that only where a straight side would
//! miss the true one by more than [`MISSES`].

use std::error::Error;

use indicate_instrument_glyphs::typeface::{Face, TextStyle, Typeface, tessellate_run};

/// How far a side of a rim may lie beside the true one, of the height of a capital: an eighth
/// of a pixel at the heights a map is lettered with.
const MISSES: f64 = 0.012;
/// The same for a letter itself, whose shape is looked at more closely than that of its rim.
const LETTER_MISSES: f64 = 0.005;
/// A gap narrower than this is closed, of the height of a capital: less than half a pixel
/// of ground shows as nothing but dirt.
const GAP: f64 = 0.04;

type AnyError = Box<dyn Error>;
type Point = [f64; 2];
/// Where a row of the letter begins and ends, for each of its parts.
type Spans = Vec<[f64; 2]>;
/// The height a row begins at, and the row.
type Row = (f64, Spans);

/// The contours of `ch` grown by `share` of the height of a capital, as `face` is lettered in
/// `style`. They have the width of the face before it is narrowed. Without a share they are
/// the letter's own, in fewer pieces.
pub(crate) fn contours(
    face: &Typeface<'_>,
    style: TextStyle,
    ch: char,
    share: f64,
) -> Result<Vec<Vec<[i16; 2]>>, AnyError> {
    let cap = f64::from(face.cap_height());
    let mut triangles = Vec::new();
    let lettered = Face::typeface(*face, style)?;
    let mut buffer = [0_u8; 4];
    let one = ch.encode_utf8(&mut buffer);
    tessellate_run(&lettered, cap as f32, one, 1.0, |triangle| {
        // Up is up in a face.
        triangles.push(triangle.map(|[x, y]| [f64::from(x), -f64::from(y)]));
    })?;
    let [gap, misses] = if share > 0.0 {
        [GAP, MISSES]
    } else {
        [0.0, LETTER_MISSES]
    };
    let letter = Grown {
        triangles,
        by: share * cap,
        gap: gap * cap,
    };
    let contours = letter.pieces(misses * cap);
    let whole = |[x, y]: Point| {
        [
            (x / f64::from(style.condense)).round() as i16,
            y.round() as i16,
        ]
    };
    let contours = contours.into_iter().map(|contour| {
        let mut points: Vec<[i16; 2]> = contour.into_iter().map(whole).collect();
        points.dedup();
        if points.first() == points.last() {
            points.pop();
        }
        points
    });
    Ok(contours.filter(|points| points.len() >= 3).collect())
}

/// A letter, by the triangles it is made of, that is grown.
struct Grown {
    triangles: Vec<[Point; 3]>,
    by: f64,
    gap: f64,
}

impl Grown {
    /// Where the row at height `y` lies in the grown letter.
    fn row(&self, y: f64) -> Spans {
        let mut spans: Spans = Vec::new();
        for triangle in &self.triangles {
            // What grows from a triangle is convex: its row has no gap.
            let mut span = [f64::INFINITY, f64::NEG_INFINITY];
            let mut reach = |x: f64| span = [span[0].min(x), span[1].max(x)];
            let next = triangle.iter().cycle().skip(1);
            for (&from, &to) in triangle.iter().zip(next) {
                self.disc(from, y)
                    .into_iter()
                    .flatten()
                    .for_each(&mut reach);
                self.side([from, to], y, &mut reach);
            }
            if span[0] <= span[1] {
                spans.push(span);
            }
        }
        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut joined: Spans = Vec::new();
        for [from, to] in spans {
            match joined.last_mut() {
                Some(last) if from <= last[1] + self.gap => last[1] = last[1].max(to),
                _ => joined.push([from, to]),
            }
        }
        joined
    }

    /// Where the row at `y` cuts the disc a corner grows to.
    fn disc(&self, [x, height]: Point, y: f64) -> Option<[f64; 2]> {
        let half = (self.by * self.by - (y - height).powi(2)).sqrt();
        half.is_finite().then_some([x - half, x + half])
    }

    /// Where the row at `y` cuts the strip that a side grows to.
    fn side(&self, [from, to]: [Point; 2], y: f64, reach: &mut impl FnMut(f64)) {
        let along = [to[0] - from[0], to[1] - from[1]];
        let long = along[0].hypot(along[1]);
        if long <= 0.0 {
            return;
        }
        let out = [-along[1] / long * self.by, along[0] / long * self.by];
        let corners = [
            [from[0] + out[0], from[1] + out[1]],
            [to[0] + out[0], to[1] + out[1]],
            [to[0] - out[0], to[1] - out[1]],
            [from[0] - out[0], from[1] - out[1]],
        ];
        let next = corners.iter().cycle().skip(1);
        for (a, b) in corners.iter().zip(next) {
            let [low, high] = if a[1] < b[1] { [a, b] } else { [b, a] };
            if low[1] <= y && y <= high[1] && low[1] < high[1] {
                reach(low[0] + (high[0] - low[0]) * (y - low[1]) / (high[1] - low[1]));
            }
        }
    }

    /// The letter in pieces, each between two heights at which it falls apart or joins.
    fn pieces(&self, misses: f64) -> Vec<Vec<Point>> {
        let heights = self.triangles.iter().flatten().map(|point| point[1]);
        let foot = (heights.clone().fold(f64::INFINITY, f64::min) - self.by).floor();
        let top = heights.fold(f64::NEG_INFINITY, f64::max) + self.by;
        let heights = std::iter::successors(Some(foot), |y| Some(y + 1.0));
        let heights = heights.take_while(|y| *y < top);
        // A row for each unit of the face, seen in its middle.
        let rows: Vec<Row> = heights.map(|y| (y, self.row(y + 0.5))).collect();
        rows.chunk_by(|(_, one), (_, other)| alike(one, other))
            .flat_map(|piece| parts(piece, misses))
            .collect()
    }
}

/// The parts of `rows`, among which nothing joins, one contour for each.
fn parts(rows: &[Row], misses: f64) -> Vec<Vec<Point>> {
    let (Some((from, first)), Some((last, end))) = (rows.first(), rows.last()) else {
        return Vec::new();
    };
    let mut kept: Vec<Row> = vec![(*from, first.clone())];
    corners(rows, misses, &mut kept);
    // The last row reaches up to where the next piece begins.
    kept.push((last + 1.0, end.clone()));
    let part = |part: usize| {
        let side = |end: usize| {
            let kept = kept.iter();
            kept.filter_map(move |(y, spans)| Some([*spans.get(part)?.get(end)?, *y]))
        };
        let mut contour: Vec<Point> = side(0).collect();
        let mut right: Vec<Point> = side(1).collect();
        right.reverse();
        contour.extend(right);
        contour
    };
    (0..first.len()).map(part).collect()
}

/// Adds the rows between the first and the last of `rows` at which the sides need a corner.
fn corners(rows: &[Row], misses: f64, kept: &mut Vec<Row>) {
    let (Some((from, first)), Some((to, last))) = (rows.first(), rows.last()) else {
        return;
    };
    let tall = to - from;
    let mut worst = (misses, None);
    for (index, (y, row)) in rows.iter().enumerate() {
        let share = (y - from) / tall;
        for ((first, last), row) in first.iter().zip(last).zip(row) {
            for ((first, last), true_one) in first.iter().zip(last).zip(row) {
                let across = first + (last - first) * share - true_one;
                // How far the true side is from the straight one, not along the row.
                let off = (across * tall / tall.hypot(last - first)).abs();
                if off > worst.0 {
                    worst = (off, Some(index));
                }
            }
        }
    }
    let (_, Some(index)) = worst else {
        return;
    };
    corners(rows.get(..=index).unwrap_or_default(), misses, kept);
    kept.extend(rows.get(index).cloned());
    corners(rows.get(index..).unwrap_or_default(), misses, kept);
}

/// Whether two rows close to one another have the same parts.
fn alike(one: &Spans, other: &Spans) -> bool {
    let meet = |(a, b): (&[f64; 2], &[f64; 2])| a[0] <= b[1] && b[0] <= a[1];
    one.len() == other.len() && one.iter().zip(other).all(meet)
}
