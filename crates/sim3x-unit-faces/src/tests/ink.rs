//! What a frame draws, read back out of its scenes in the screen's own pixels.

use indicate_instrument_scene::{Cmd, FaceSlot, HAlign, PaintMode, SceneCmds};
use sim_glass::{Faces, Rect, Rgba8, UnitFrame};

use crate::navigator::measured::is_unit;

/// Some lettering and the room it takes: of one that is turned the room round it, and of one behind
/// the edge of a window the part that is seen.
#[derive(Debug, Clone)]
pub(super) struct Word {
    /// When it is drawn: after everything with a lower number.
    pub(super) nth: usize,
    pub(super) text: String,
    pub(super) over: Rect,
    pub(super) colour: Rgba8,
}

impl Word {
    /// Whether `next` was drawn right after it and stands right behind it. Around a dash there is a
    /// gap, which is no more than a part of its height.
    fn goes_on_with(&self, next: &Self) -> bool {
        let gap = next.over.x - self.over.right();
        let has_dash = self.text.ends_with('_') || next.text.starts_with('_');
        let widest = if has_dash { 0.3 * self.over.h } else { 0.1 };
        self.nth + 1 == next.nth && (-0.1..widest).contains(&gap)
    }

    /// Makes `next` a part of it.
    fn take(&mut self, next: &Self) {
        self.over = over(&[self.over, next.over].map(corners).concat());
        self.text.push_str(&next.text);
        self.nth = next.nth;
    }
}

/// Something that is filled or framed, or a line, and its colour.
#[derive(Debug, Clone)]
pub(super) struct Shape {
    /// When it is drawn, as for a word.
    pub(super) nth: usize,
    pub(super) over: Rect,
    /// The mean of its corners, which lies away from the tip of an arrow.
    pub(super) mean: [f32; 2],
    pub(super) colour: Rgba8,
}

/// Everything a frame draws.
#[derive(Debug, Clone, Default)]
pub(super) struct Ink {
    pub(super) words: Vec<Word>,
    pub(super) fills: Vec<Shape>,
    pub(super) strokes: Vec<Shape>,
}

/// The paint a scene draws with, and where.
#[derive(Debug, Clone, Copy)]
struct Pen {
    fill: Rgba8,
    stroke: Rgba8,
    face: FaceSlot,
    origin: [f32; 2],
    turned: f32,
    window: Option<Rect>,
}

impl Pen {
    /// Where the point `x`, `y` of the scene is on the screen.
    fn at(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let ((sin, cos), [left, top]) = (self.turned.sin_cos(), self.origin);
        [left + x * cos - y * sin, top + x * sin + y * cos]
    }

    /// The room on the screen that `of` takes there, if any of it is in the window.
    fn seen(&self, of: Rect) -> Option<Rect> {
        let over = over(&corners(of).map(|corner| self.at(corner)));
        self.window
            .map_or(Some(over), |window| common(over, window))
    }
}

fn corners(of: Rect) -> [[f32; 2]; 4] {
    [
        [of.x, of.y],
        [of.right(), of.y],
        [of.right(), of.bottom()],
        [of.x, of.bottom()],
    ]
}

/// The room that `points` take.
fn over(points: &[[f32; 2]]) -> Rect {
    let edge = |of: usize, pick: fn(f32, f32) -> f32| {
        points.iter().map(|point| point[of]).reduce(pick).unwrap()
    };
    let [left, top] = [edge(0, f32::min), edge(1, f32::min)];
    let [right, foot] = [edge(0, f32::max), edge(1, f32::max)];
    Rect::new(left, top, right - left, foot - top)
}

impl Ink {
    /// The ink of every scene of `frame`.
    pub(super) fn of(frame: &UnitFrame) -> Self {
        Self::as_lettered(frame).with_dashes()
    }

    /// The same, in which each dash of an empty field is a word.
    pub(super) fn as_lettered(frame: &UnitFrame) -> Self {
        let faces = Faces::load().unwrap();
        let mut ink = Self::default();
        for slot in frame.sheets.iter().flat_map(|sheet| &sheet.scenes) {
            ink.read(&faces, &slot.scene, [slot.rect.x, slot.rect.y]);
        }
        ink
    }

    /// The same, in which a value and its unit are one word again: the unit is lettered in a size of
    /// its own right behind the figures.
    pub(super) fn with_units(mut self) -> Self {
        let mut was_unit = false;
        for word in std::mem::take(&mut self.words) {
            let is_unit = is_unit(&word.text);
            let turns = was_unit != is_unit;
            was_unit = is_unit;
            let before = self.words.last_mut();
            match before.filter(|before| turns && before.goes_on_with(&word)) {
                Some(value) => value.take(&word),
                None => self.words.push(word),
            }
        }
        self
    }

    /// The same, in which a word with the dashes of an empty field is one again: each of them is
    /// lettered on its own.
    fn with_dashes(mut self) -> Self {
        for word in std::mem::take(&mut self.words) {
            let before = self.words.last_mut().filter(|before| {
                let both = [&before.text, &word.text];
                let is_empty = both.iter().any(|text| text.contains('_'))
                    && !both.iter().any(|text| text.contains(char::is_alphanumeric));
                is_empty && before.goes_on_with(&word)
            });
            match before {
                Some(before) => before.take(&word),
                None => self.words.push(word),
            }
        }
        self
    }

    /// Reads a scene whose origin is at `origin` on the screen.
    fn read(&mut self, faces: &Faces, scene: &[u8], origin: [f32; 2]) {
        let mut pen = Pen {
            fill: Rgba8::rgb(0, 0, 0),
            stroke: Rgba8::rgb(0, 0, 0),
            face: FaceSlot::DEFAULT,
            origin,
            turned: 0.0,
            window: None,
        };
        let mut saved = Vec::new();
        for command in SceneCmds::new(scene).unwrap() {
            match command.unwrap() {
                Cmd::Stroke { color, .. } => pen.stroke = color,
                Cmd::FillColor { color } => pen.fill = color,
                Cmd::Font { slot } => pen.face = slot,
                Cmd::Text {
                    x,
                    y,
                    size,
                    anchor,
                    text,
                } => {
                    let face = faces.table().face(pen.face.0);
                    let wide = face.advance_width(size, text).unwrap();
                    let left = match anchor.h {
                        HAlign::Left => x,
                        HAlign::Center => x - wide / 2.0,
                        HAlign::Right => x - wide,
                    };
                    let over = pen.seen(Rect::new(left, y - size / 2.0, wide, size));
                    let nth = self.next();
                    self.words.extend(over.map(|over| Word {
                        nth,
                        text: text.to_owned(),
                        over,
                        colour: pen.fill,
                    }));
                }
                Cmd::Line { x1, y1, x2, y2 } => {
                    self.stroke(&[[x1, y1], [x2, y2]], pen);
                }
                Cmd::Polyline { points } => {
                    let points: Vec<_> = points.iter().collect();
                    self.stroke(&points, pen);
                }
                Cmd::Polygon { mode, points } => {
                    let points: Vec<_> = points.iter().collect();
                    self.shape(mode, &points, pen);
                }
                Cmd::Rect { mode, x, y, w, h } => {
                    self.shape(mode, &corners(Rect::new(x, y, w, h)), pen);
                }
                Cmd::Circle { mode, cx, cy, r } => {
                    let round = Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r);
                    self.shape(mode, &corners(round), pen);
                }
                Cmd::Arc {
                    cx,
                    cy,
                    r,
                    start,
                    sweep,
                } => {
                    let on = |angle: f32| [cx + r * angle.cos(), cy + r * angle.sin()];
                    self.stroke(&[start, start + sweep / 2.0, start + sweep].map(on), pen);
                }
                Cmd::Save => saved.push(pen),
                Cmd::Restore => pen = saved.pop().unwrap(),
                Cmd::Translate { x, y } => pen.origin = pen.at([x, y]),
                Cmd::Rotate { radians } => pen.turned += radians,
                Cmd::ClipRect { x, y, w, h } => {
                    // One of no size leaves nothing to see.
                    let nothing = Rect::new(-1.0, -1.0, 0.0, 0.0);
                    let window = pen.seen(Rect::new(x, y, w, h));
                    pen.window = Some(window.unwrap_or(nothing));
                }
                _ => {}
            }
        }
    }

    /// The number of what is drawn next.
    fn next(&self) -> usize {
        self.words.len() + self.fills.len() + self.strokes.len()
    }

    fn shape(&mut self, mode: PaintMode, points: &[[f32; 2]], pen: Pen) {
        if mode == PaintMode::Stroke {
            return self.stroke(points, pen);
        }
        let shape = self.shown(points, pen, pen.fill);
        self.fills.extend(shape);
    }

    fn stroke(&mut self, points: &[[f32; 2]], pen: Pen) {
        let shape = self.shown(points, pen, pen.stroke);
        self.strokes.extend(shape);
    }

    fn shown(&self, points: &[[f32; 2]], pen: Pen, colour: Rgba8) -> Option<Shape> {
        let of = |axis: usize| points.iter().map(|at| at[axis]).sum::<f32>() / points.len() as f32;
        Some(Shape {
            nth: self.next(),
            over: pen.seen(over(points))?,
            mean: pen.at([of(0), of(1)]),
            colour,
        })
    }

    /// Whether something that is filled between `under` and `above` hides the first where they meet.
    pub(super) fn parts(&self, under: &Word, above: &Word) -> bool {
        let Some(common) = common(under.over, above.over) else {
            return true;
        };
        self.fills.iter().any(|fill| {
            (under.nth..above.nth).contains(&fill.nth)
                && fill.colour.a == u8::MAX
                && lies_in(common, fill.over)
        })
    }

    /// The one word `text`.
    pub(super) fn word(&self, text: &str) -> &Word {
        let mut found = self.words.iter().filter(|word| word.text == text);
        let word = found
            .next()
            .unwrap_or_else(|| panic!("no {text} among {:?}", self.words));
        assert_eq!(found.count(), 0, "{text} stands there twice");
        word
    }

    /// Whether `text` stands there.
    pub(super) fn says(&self, text: &str) -> bool {
        self.words.iter().any(|word| word.text == text)
    }
}

/// Whether `inner` lies in `outer`, to a tenth of a pixel.
pub(super) fn lies_in(inner: Rect, outer: Rect) -> bool {
    const TENTH: f32 = 0.1;
    inner.x >= outer.x - TENTH
        && inner.y >= outer.y - TENTH
        && inner.right() <= outer.right() + TENTH
        && inner.bottom() <= outer.bottom() + TENTH
}

/// The room that two of them have in common.
pub(super) fn common(one: Rect, other: Rect) -> Option<Rect> {
    let (left, top) = (one.x.max(other.x), one.y.max(other.y));
    let (wide, high) = (
        one.right().min(other.right()) - left,
        one.bottom().min(other.bottom()) - top,
    );
    (wide > 0.0 && high > 0.0).then(|| Rect::new(left, top, wide, high))
}
