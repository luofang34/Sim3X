//! What a frame draws, read back out of its scenes in the screen's own pixels.

use indicate_instrument_scene::{Cmd, FaceSlot, PaintMode, SceneCmds};
use sim_glass::{Point, Rect, Rgba8, UnitFrame, is_rim, pt};

/// A chain of lines.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Line {
    pub(super) points: Vec<Point>,
    pub(super) width: f32,
    pub(super) colour: Rgba8,
}

/// Some lettering and the place it is anchored at.
#[derive(Debug, Clone)]
pub(super) struct Word {
    pub(super) text: String,
    pub(super) at: Point,
    pub(super) size: f32,
    pub(super) face: FaceSlot,
    pub(super) colour: Rgba8,
    /// The colour of the edge round its letters.
    pub(super) edge: Option<Rgba8>,
}

/// Something filled with a colour.
#[derive(Debug, Clone)]
pub(super) struct Fill {
    /// Its middle.
    pub(super) at: Point,
    /// What it covers.
    pub(super) over: Rect,
    pub(super) colour: Rgba8,
    /// How many corners it has; none for a disc.
    pub(super) corners: usize,
    /// The first of its corners.
    pub(super) first: Point,
    /// How many of the frame's lines were drawn before it, and so lie beneath it.
    pub(super) lines_before: usize,
}

/// A circle drawn as a line.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ring {
    pub(super) at: Point,
    pub(super) radius: f32,
    pub(super) colour: Rgba8,
}

/// Everything a frame draws.
#[derive(Debug, Clone, Default)]
pub(super) struct Ink {
    pub(super) lines: Vec<Line>,
    pub(super) words: Vec<Word>,
    pub(super) fills: Vec<Fill>,
    pub(super) rings: Vec<Ring>,
    /// The parts of circles drawn as lines: the dashes of a ring are so many.
    pub(super) arcs: Vec<Ring>,
}

/// Where the coordinates and the paint of a scene are.
#[derive(Debug, Clone, Copy)]
struct Pen {
    origin: Point,
    turned: f32,
    stroke: Rgba8,
    fill: Rgba8,
    width: f32,
    face: FaceSlot,
}

impl Pen {
    fn place(&self, [x, y]: [f32; 2]) -> Point {
        let (sin, cos) = self.turned.sin_cos();
        pt(
            self.origin.x + x * cos - y * sin,
            self.origin.y + x * sin + y * cos,
        )
    }

    fn line(&self, points: impl IntoIterator<Item = [f32; 2]>) -> Line {
        Line {
            points: points.into_iter().map(|p| self.place(p)).collect(),
            width: self.width,
            colour: self.stroke,
        }
    }
}

fn fills(mode: PaintMode) -> bool {
    mode != PaintMode::Stroke
}

impl Ink {
    /// How often `figure` stands beside its unit, whichever way that is written.
    pub(super) fn figures(&self, figure: &str, unit: &str) -> usize {
        match unit.chars().count() {
            0 => self.count(figure),
            2 => self.measured(figure, unit),
            _ => {
                let stands = |words: &&[Word]| {
                    let [after, word] = words else {
                        return false;
                    };
                    let foot = |word: &Word| word.at.y + word.size / 2.0;
                    let level = (foot(word) - foot(after)).abs() < 0.01;
                    let named = after.text == unit.to_lowercase();
                    level && word.at.x < after.at.x && word.text == figure && named
                };
                self.words.windows(2).filter(stands).count()
            }
        }
    }

    /// How often `figure` is lettered with the two letters of its unit beside it, the first
    /// over the second. The degree sign is a ring as large as a small letter.
    pub(super) fn measured(&self, figure: &str, unit: &str) -> usize {
        let unit = unit.replace('°', "o");
        let stands = |words: &&[Word]| {
            let [upper, lower, word] = words else {
                return false;
            };
            let beside = upper.at.x == lower.at.x && word.at.x < upper.at.x;
            let over = upper.at.y < word.at.y && word.at.y < lower.at.y;
            let written = format!("{}{}", upper.text, lower.text);
            beside && over && word.text == figure && written.eq_ignore_ascii_case(&unit)
        };
        self.words.windows(3).filter(stands).count()
    }

    /// The ink of every scene of `frame`.
    pub(super) fn of(frame: &UnitFrame) -> Self {
        let mut ink = Self::default();
        for sheet in &frame.sheets {
            for slot in &sheet.scenes {
                ink.read(&slot.scene);
            }
        }
        ink
    }

    fn read(&mut self, scene: &[u8]) {
        let mut pen = Pen {
            origin: pt(0.0, 0.0),
            turned: 0.0,
            stroke: Rgba8::rgb(0, 0, 0),
            fill: Rgba8::rgb(0, 0, 0),
            width: 0.0,
            face: FaceSlot::DEFAULT,
        };
        let mut rim = None;
        let mut saved = Vec::new();
        for command in SceneCmds::new(scene).unwrap() {
            match command.unwrap() {
                Cmd::Save => saved.push(pen),
                Cmd::Restore => pen = saved.pop().unwrap(),
                Cmd::Translate { x, y } => pen.origin = pen.place([x, y]),
                Cmd::Rotate { radians } => pen.turned += radians,
                Cmd::Stroke { color, width } => (pen.stroke, pen.width) = (color, width),
                Cmd::Font { slot } => pen.face = slot,
                Cmd::Line { x1, y1, x2, y2 } => {
                    self.lines.push(pen.line([[x1, y1], [x2, y2]]));
                }
                Cmd::Polyline { points } => self.lines.push(pen.line(points.iter())),
                Cmd::Text {
                    x, y, text, size, ..
                } => {
                    let word = Word {
                        text: text.to_owned(),
                        at: pen.place([x, y]),
                        size,
                        face: pen.face,
                        colour: pen.fill,
                        edge: None,
                    };
                    if is_rim(pen.face) {
                        rim = Some(word);
                    } else {
                        self.word(word, rim.take());
                    }
                }
                Cmd::FillColor { color } => pen.fill = color,
                Cmd::Polygon { mode, points } if fills(mode) => {
                    let edge: Vec<_> = points.iter().collect();
                    self.fill(&pen, &edge, edge.len());
                }
                Cmd::Rect { mode, x, y, w, h } if fills(mode) => {
                    let edge = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
                    self.fill(&pen, &edge, 4);
                }
                Cmd::Circle { mode, cx, cy, r } if fills(mode) => {
                    let edge = [[cx - r, cy], [cx, cy - r], [cx + r, cy], [cx, cy + r]];
                    self.fill(&pen, &edge, 0);
                }
                Cmd::Circle { cx, cy, r, .. } => self.rings.push(Ring {
                    at: pen.place([cx, cy]),
                    radius: r,
                    colour: pen.stroke,
                }),
                Cmd::Arc { cx, cy, r, .. } => self.arcs.push(Ring {
                    at: pen.place([cx, cy]),
                    radius: r,
                    colour: pen.stroke,
                }),
                _ => {}
            }
        }
    }

    /// Takes a word, and the `rim` beneath it: the same word at the same place.
    fn word(&mut self, mut word: Word, rim: Option<Word>) {
        if let Some(rim) = rim {
            let of = |word: &Word| (word.text.clone(), word.at, word.size);
            assert_eq!(of(&rim), of(&word), "a rim without its letters");
            word.edge = Some(rim.colour);
        }
        self.words.push(word);
    }

    fn fill(&mut self, pen: &Pen, edge: &[[f32; 2]], corners: usize) {
        let edge: Vec<Point> = edge.iter().map(|p| pen.place(*p)).collect();
        let count = edge.len() as f32;
        let sum = edge
            .iter()
            .fold(pt(0.0, 0.0), |sum, p| pt(sum.x + p.x, sum.y + p.y));
        let [mut low, mut high] = [edge[0]; 2];
        for p in &edge {
            low = pt(low.x.min(p.x), low.y.min(p.y));
            high = pt(high.x.max(p.x), high.y.max(p.y));
        }
        self.fills.push(Fill {
            at: pt(sum.x / count, sum.y / count),
            over: Rect::new(low.x, low.y, high.x - low.x, high.y - low.y),
            colour: pen.fill,
            corners,
            first: edge[0],
            lines_before: self.lines.len(),
        });
    }

    /// How often `text` alone is lettered.
    pub(super) fn count(&self, text: &str) -> usize {
        self.words.iter().filter(|word| word.text == text).count()
    }

    /// Whether `text` is lettered in `rect`.
    pub(super) fn says(&self, rect: Rect, text: &str) -> bool {
        self.words_in(rect).any(|word| word.text == text)
    }

    /// The words in `rect`.
    pub(super) fn words_in(&self, rect: Rect) -> impl Iterator<Item = &Word> + '_ {
        self.words.iter().filter(move |word| rect.contains(word.at))
    }

    /// The lines of `colour`.
    pub(super) fn lines_of(&self, colour: Rgba8) -> impl Iterator<Item = &Line> + '_ {
        self.lines.iter().filter(move |line| line.colour == colour)
    }
}
