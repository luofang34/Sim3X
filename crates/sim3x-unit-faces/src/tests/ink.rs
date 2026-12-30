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
    /// The picture of the frame that it is in.
    scene: usize,
    /// It is lettered with an edge.
    has_edge: bool,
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
    /// The same with the width of its line.
    pub(super) reach: Rect,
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
    /// How many pictures the frame has.
    scenes: usize,
    /// Whether the frame has a map beneath its scenes.
    has_map: bool,
    /// Monotonic draw order counter, unaffected when an edge copy is removed.
    drawn: usize,
    /// Draw index of the most recent fill, separating rimmed pairs from overwritten text.
    last_fill: usize,
}

/// The paint a scene draws with, and where.
#[derive(Debug, Clone, Copy)]
struct Pen {
    fill: Rgba8,
    stroke: Rgba8,
    wide: f32,
    face: FaceSlot,
    origin: [f32; 2],
    turned: f32,
    window: Option<Rect>,
}

impl Pen {
    /// That with which a scene begins whose origin is at `origin` on the screen.
    const fn of_scene(origin: [f32; 2]) -> Self {
        Self {
            fill: Rgba8::rgb(0, 0, 0),
            stroke: Rgba8::rgb(0, 0, 0),
            wide: 0.0,
            face: FaceSlot::DEFAULT,
            origin,
            turned: 0.0,
            window: None,
        }
    }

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

    /// The room on the screen that `of` takes there, of which some is in the window.
    fn cut(&self, of: Rect) -> Rect {
        let points = corners(of).map(|corner| self.at(corner));
        let Some(window) = self.window else {
            return over(&points);
        };
        let [right, foot] = [window.right(), window.bottom()];
        over(&points.map(|[x, y]| [x.clamp(window.x, right), y.clamp(window.y, foot)]))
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

/// The corners of the lines from each of `points` to the next, which are so `wide`.
fn sides(points: &[[f32; 2]], wide: f32) -> Vec<[f32; 2]> {
    let lines = points.windows(2).flat_map(|line| {
        let ([x, y], [to_x, to_y]) = (line[0], line[1]);
        let long = (to_x - x).hypot(to_y - y).max(f32::EPSILON);
        let [aside, up] = [(to_y - y) / long, (x - to_x) / long].map(|of| of * wide / 2.0);
        [
            [x + aside, y + up],
            [x - aside, y - up],
            [to_x + aside, to_y + up],
            [to_x - aside, to_y - up],
        ]
    });
    points.iter().copied().chain(lines).collect()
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
    /// The ink holding only `words`, for assertions restricted to a region of a frame.
    pub(super) fn of_words(words: Vec<Word>) -> Self {
        Self {
            words,
            ..Self::default()
        }
    }

    /// The ink of every scene of `frame`.
    pub(super) fn of(frame: &UnitFrame) -> Self {
        Self::as_lettered(frame).with_dashes()
    }

    /// The same, in which each dash of an empty field is a word.
    pub(super) fn as_lettered(frame: &UnitFrame) -> Self {
        let faces = Faces::load().unwrap();
        let mut ink = Self {
            has_map: frame.sheets.iter().any(|sheet| !sheet.maps.is_empty()),
            ..Self::default()
        };
        for slot in frame.sheets.iter().flat_map(|sheet| &sheet.scenes) {
            ink.read(&faces, &slot.scene, [slot.rect.x, slot.rect.y]);
            ink.scenes += 1;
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
        let mut pen = Pen::of_scene(origin);
        let mut saved = Vec::new();
        for command in SceneCmds::new(scene).unwrap() {
            match command.unwrap() {
                Cmd::Stroke { color, width } => (pen.stroke, pen.wide) = (color, width),
                Cmd::FillColor { color } => pen.fill = color,
                Cmd::Font { slot } => pen.face = slot,
                Cmd::Text {
                    x,
                    y,
                    size,
                    anchor,
                    text,
                } => self.record_text(faces, pen, (x, y, size, anchor.h), text),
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

    fn record_text(
        &mut self,
        faces: &Faces,
        pen: Pen,
        (x, y, size, align): (f32, f32, f32, HAlign),
        text: &str,
    ) {
        let face = faces.table().face(pen.face.0);
        let wide = face.advance_width(size, text).unwrap();
        let left = match align {
            HAlign::Left => x,
            HAlign::Center => x - wide / 2.0,
            HAlign::Right => x - wide,
        };
        let over = pen.seen(Rect::new(left, y - size / 2.0, wide, size));
        // A word with an edge is lettered twice, the edge first. For celled runs
        // (such as dashes), all edge glyphs precede all fill glyphs.
        let is_edge = |before: &Word| {
            before.scene == self.scenes
                && before.nth >= self.last_fill
                && before.text == text
                && Some(before.over) == over
                && before.colour != pen.fill
        };
        let edge_nth = self
            .words
            .iter()
            .rposition(is_edge)
            .map(|at| self.words.remove(at).nth);
        let has_edge = edge_nth.is_some();
        let nth = edge_nth.unwrap_or_else(|| self.next());
        self.words.extend(over.map(|over| Word {
            nth,
            text: text.to_owned(),
            over,
            colour: pen.fill,
            scene: self.scenes,
            has_edge,
        }));
    }

    /// The number of what is drawn next.
    fn next(&mut self) -> usize {
        let nth = self.drawn;
        self.drawn += 1;
        nth
    }

    fn shape(&mut self, mode: PaintMode, points: &[[f32; 2]], pen: Pen) {
        if mode == PaintMode::Stroke {
            let closed: Vec<_> = points.iter().chain(points.first()).copied().collect();
            let shape = self.shown(points, &sides(&closed, pen.wide), pen, pen.stroke);
            return self.strokes.extend(shape);
        }
        let shape = self.shown(points, points, pen, pen.fill);
        if let Some(fill) = &shape {
            self.last_fill = fill.nth;
        }
        self.fills.extend(shape);
    }

    fn stroke(&mut self, points: &[[f32; 2]], pen: Pen) {
        let shape = self.shown(points, &sides(points, pen.wide), pen, pen.stroke);
        self.strokes.extend(shape);
    }

    /// The shape with these corners, which is drawn as far as to `reach`.
    fn shown(
        &mut self,
        points: &[[f32; 2]],
        reach: &[[f32; 2]],
        pen: Pen,
        colour: Rgba8,
    ) -> Option<Shape> {
        let of = |axis: usize| points.iter().map(|at| at[axis]).sum::<f32>() / points.len() as f32;
        // A line that runs up or across has room only with its width.
        let reach = pen.seen(over(reach))?;
        Some(Shape {
            nth: self.next(),
            over: pen.cut(over(points)),
            reach,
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

    /// Whether `under` is a name of a map that passes beneath `above`, lettering of the unit itself
    /// which stands still there and has an edge to be told from such names (fig. 8-45). That is in
    /// the last two pictures of a page with a map: around the aircraft, and around the map.
    pub(super) fn passes_beneath(&self, under: &Word, above: &Word) -> bool {
        self.has_map
            && above.has_edge
            && under.scene < above.scene
            && above.scene + 2 >= self.scenes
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
