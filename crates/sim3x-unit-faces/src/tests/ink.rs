//! What a frame draws, read back out of its scenes in the screen's own pixels.

use indicate_instrument_scene::{Cmd, FaceSlot, HAlign, PaintMode, SceneCmds};
use sim_glass::{Faces, Rect, Rgba8, UnitFrame};

/// Some lettering and the room it takes.
#[derive(Debug, Clone)]
pub(super) struct Word {
    pub(super) text: String,
    pub(super) over: Rect,
    pub(super) colour: Rgba8,
}

/// Something that is filled or framed, or a line, and its colour.
#[derive(Debug, Clone)]
pub(super) struct Shape {
    pub(super) over: Rect,
    pub(super) colour: Rgba8,
}

/// Everything a frame draws.
#[derive(Debug, Clone, Default)]
pub(super) struct Ink {
    pub(super) words: Vec<Word>,
    pub(super) fills: Vec<Shape>,
    pub(super) strokes: Vec<Shape>,
}

/// The paint a scene draws with.
#[derive(Debug, Clone, Copy)]
struct Pen {
    fill: Rgba8,
    stroke: Rgba8,
    face: FaceSlot,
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
        let faces = Faces::load().unwrap();
        let mut ink = Self::default();
        for slot in frame.sheets.iter().flat_map(|sheet| &sheet.scenes) {
            ink.read(&faces, &slot.scene, [slot.rect.x, slot.rect.y]);
        }
        ink
    }

    /// Reads a scene that moves and turns nothing, as those of the units do. What it saves and
    /// restores is the paint of its layers.
    fn read(&mut self, faces: &Faces, scene: &[u8], [dx, dy]: [f32; 2]) {
        let mut pen = Pen {
            fill: Rgba8::rgb(0, 0, 0),
            stroke: Rgba8::rgb(0, 0, 0),
            face: FaceSlot::DEFAULT,
        };
        let mut saved = Vec::new();
        let on_screen = |of: Rect| Rect::new(of.x + dx, of.y + dy, of.w, of.h);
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
                    self.words.push(Word {
                        text: text.to_owned(),
                        over: on_screen(Rect::new(left, y - size / 2.0, wide, size)),
                        colour: pen.fill,
                    });
                }
                Cmd::Line { x1, y1, x2, y2 } => {
                    self.stroke(on_screen(over(&[[x1, y1], [x2, y2]])), pen);
                }
                Cmd::Polyline { points } => {
                    let points: Vec<_> = points.iter().collect();
                    self.stroke(on_screen(over(&points)), pen);
                }
                Cmd::Polygon { mode, points } => {
                    let points: Vec<_> = points.iter().collect();
                    self.shape(mode, on_screen(over(&points)), pen);
                }
                Cmd::Rect { mode, x, y, w, h } => {
                    self.shape(mode, on_screen(Rect::new(x, y, w, h)), pen);
                }
                Cmd::Circle { mode, cx, cy, r } => {
                    let round = Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r);
                    self.shape(mode, on_screen(round), pen);
                }
                Cmd::Save => saved.push(pen),
                Cmd::Restore => pen = saved.pop().unwrap(),
                Cmd::Translate { .. } | Cmd::Rotate { .. } => {
                    panic!("the reader follows no change of the coordinates")
                }
                _ => {}
            }
        }
    }

    fn shape(&mut self, mode: PaintMode, over: Rect, pen: Pen) {
        if mode == PaintMode::Stroke {
            return self.stroke(over, pen);
        }
        self.fills.push(Shape {
            over,
            colour: pen.fill,
        });
    }

    fn stroke(&mut self, over: Rect, pen: Pen) {
        self.strokes.push(Shape {
            over,
            colour: pen.stroke,
        });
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

/// Whether two of them have room in common.
pub(super) fn meet(one: Rect, other: Rect) -> bool {
    one.x < other.right()
        && other.x < one.right()
        && one.y < other.bottom()
        && other.y < one.bottom()
}
