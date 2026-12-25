//! What a frame is painted with, read back from its scenes: each stroke, shape and word with
//! its colour and its place on the screen.

use indicate_instrument_scene::{Cmd, PaintMode, SceneCmds};
use sim_glass::{Point, Rect, Rgba8, UnitFrame, pt};

use crate::unit::style::UNIT_CELL;

/// What a mark is.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shape {
    Word(String),
    /// A line, or several from corner to corner.
    Stroke,
    Filled,
    Outline,
    Disc(f32),
    Ring(f32),
    /// A part of a circle of this radius.
    Arc(f32),
}

/// Something painted.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Mark {
    pub(super) shape: Shape,
    pub(super) colour: Rgba8,
    /// Its corners on the screen; the middle of a disc or a ring, the anchor of a word, where
    /// an arc begins and where it ends.
    pub(super) at: Vec<Point>,
}

impl Mark {
    /// The middle of its corners.
    pub(super) fn middle(&self) -> Point {
        let count = self.at.len() as f32;
        let sum = |of: fn(&Point) -> f32| self.at.iter().map(of).sum::<f32>() / count;
        pt(sum(|at| at.x), sum(|at| at.y))
    }

    /// Whether `place` lies within the line round its corners: a line to the right from there
    /// crosses that one an odd number of times.
    pub(super) fn covers(&self, place: Point) -> bool {
        let next = self.at.iter().cycle().skip(1);
        let crossed = self.at.iter().zip(next).filter(|(a, b)| {
            let passes = (a.y > place.y) != (b.y > place.y);
            passes && place.x < a.x + (b.x - a.x) * (place.y - a.y) / (b.y - a.y)
        });
        crossed.count() % 2 == 1
    }
}

/// How coordinates are turned and moved: the images of the two axes and of the origin.
#[derive(Debug, Clone, Copy)]
struct Turned([f32; 6]);

impl Turned {
    fn of(self, x: f32, y: f32) -> Point {
        let [a, b, c, d, e, f] = self.0;
        pt(a * x + c * y + e, b * x + d * y + f)
    }

    fn moved(self, x: f32, y: f32) -> Self {
        let [a, b, c, d, ..] = self.0;
        let at = self.of(x, y);
        Self([a, b, c, d, at.x, at.y])
    }

    fn rotated(self, clockwise_rad: f32) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let (sin, cos) = clockwise_rad.sin_cos();
        let first = [a * cos + c * sin, b * cos + d * sin];
        let second = [c * cos - a * sin, d * cos - b * sin];
        Self([first[0], first[1], second[0], second[1], e, f])
    }

    /// The place in these coordinates of `at` on the screen; they are never stretched.
    fn back(self, at: Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        let (x, y) = (at.x - e, at.y - f);
        pt(a * x + b * y, c * x + d * y)
    }
}

#[derive(Debug, Clone)]
struct State {
    turned: Turned,
    fill: Rgba8,
    stroke: Rgba8,
    clips: Vec<(Turned, Rect)>,
}

impl State {
    fn mark(&self, shape: Shape, places: impl IntoIterator<Item = [f32; 2]>) -> Mark {
        let filled = matches!(shape, Shape::Word(_) | Shape::Filled | Shape::Disc(_));
        Mark {
            shape,
            colour: if filled { self.fill } else { self.stroke },
            at: places
                .into_iter()
                .map(|[x, y]| self.turned.of(x, y))
                .collect(),
        }
    }

    /// Whether `mark` reaches into every window it is clipped to.
    fn shows(&self, mark: &Mark) -> bool {
        self.clips.iter().all(|(turned, window)| {
            let within: Vec<_> = mark.at.iter().map(|at| turned.back(*at)).collect();
            let reach = |of: fn(&Point) -> f32| {
                let places = within.iter().map(of);
                [
                    places.clone().fold(f32::MAX, f32::min),
                    places.fold(f32::MIN, f32::max),
                ]
            };
            let ([left, right], [top, bottom]) = (reach(|at| at.x), reach(|at| at.y));
            right >= window.x
                && left < window.right()
                && bottom >= window.y
                && top < window.bottom()
        })
    }
}

fn shapes(mode: PaintMode, filled: Shape, line: Shape) -> Vec<Shape> {
    match mode {
        PaintMode::Fill => vec![filled],
        PaintMode::Stroke => vec![line],
        PaintMode::FillStroke => vec![filled, line],
    }
}

/// Everything painted in `frame`, the lowest first.
pub(super) fn marks(frame: &UnitFrame) -> Vec<Mark> {
    let scenes = frame.sheets.iter().flat_map(|sheet| &sheet.scenes);
    scenes
        .flat_map(|slot| scene(&slot.scene, slot.rect))
        .collect()
}

fn scene(bytes: &[u8], at: Rect) -> Vec<Mark> {
    let mut state = State {
        turned: Turned([1.0, 0.0, 0.0, 1.0, at.x, at.y]),
        fill: Rgba8::rgb(0, 0, 0),
        stroke: Rgba8::rgb(0, 0, 0),
        clips: Vec::new(),
    };
    let mut saved = Vec::new();
    let mut found = Vec::new();
    for command in SceneCmds::new(bytes).unwrap() {
        let command = command.unwrap();
        let painted: Vec<Mark> = match command {
            Cmd::Save => {
                saved.push(state.clone());
                continue;
            }
            Cmd::Restore => {
                state = saved.pop().unwrap();
                continue;
            }
            Cmd::Translate { x, y } => {
                state.turned = state.turned.moved(x, y);
                continue;
            }
            Cmd::Rotate { radians } => {
                state.turned = state.turned.rotated(radians);
                continue;
            }
            Cmd::FillColor { color } => {
                state.fill = color;
                continue;
            }
            Cmd::Stroke { color, .. } => {
                state.stroke = color;
                continue;
            }
            Cmd::ClipRect { x, y, w, h } => {
                state.clips.push((state.turned, Rect::new(x, y, w, h)));
                continue;
            }
            other => painted(&state, &other),
        };
        for mark in painted.into_iter().filter(|mark| state.shows(mark)) {
            if !found
                .last_mut()
                .is_some_and(|last| in_next_cell(last, &mark))
            {
                found.push(mark);
            }
        }
    }
    found
}

/// Whether `letter` stands in the cell after the last letter of the unit `word`, which it is
/// then a part of.
fn in_next_cell(word: &mut Mark, letter: &Mark) -> bool {
    let (Shape::Word(before), Shape::Word(next)) = (&mut word.shape, &letter.shape) else {
        return false;
    };
    let joined =
        word.colour == letter.colour && follows((before, word.at[0]), (next, letter.at[0]));
    if joined {
        before.push_str(next);
    }
    joined
}

/// Whether the one letter `next` stands in the cell after the unit `word`.
pub(super) fn follows((word, from): (&str, Point), (next, to): (&str, Point)) -> bool {
    let cells = word.chars().count() as f32 * UNIT_CELL;
    let level = (to.y - from.y).abs() < 0.01;
    next.chars().count() == 1 && level && (to.x - from.x - cells).abs() < 0.01
}

fn painted(state: &State, command: &Cmd<'_>) -> Vec<Mark> {
    match command {
        Cmd::Line { x1, y1, x2, y2 } => {
            vec![state.mark(Shape::Stroke, [[*x1, *y1], [*x2, *y2]])]
        }
        Cmd::Polyline { points } => vec![state.mark(Shape::Stroke, points.iter())],
        Cmd::Polygon { mode, points } => shapes(*mode, Shape::Filled, Shape::Outline)
            .into_iter()
            .map(|shape| state.mark(shape, points.iter()))
            .collect(),
        Cmd::Rect { mode, x, y, w, h } => {
            let corners = [[*x, *y], [x + w, *y], [x + w, y + h], [*x, y + h]];
            shapes(*mode, Shape::Filled, Shape::Outline)
                .into_iter()
                .map(|shape| state.mark(shape, corners))
                .collect()
        }
        Cmd::Circle { mode, cx, cy, r } => shapes(*mode, Shape::Disc(*r), Shape::Ring(*r))
            .into_iter()
            .map(|shape| state.mark(shape, [[*cx, *cy]]))
            .collect(),
        Cmd::Arc {
            cx,
            cy,
            r,
            start,
            sweep,
        } => {
            let at = |angle: f32| [cx + r * angle.cos(), cy + r * angle.sin()];
            vec![state.mark(Shape::Arc(*r), [at(*start), at(start + sweep)])]
        }
        Cmd::Text { x, y, text, .. } => {
            vec![state.mark(Shape::Word((*text).to_owned()), [[*x, *y]])]
        }
        _ => Vec::new(),
    }
}

/// The commands of the longest scene in `frame`.
pub(super) fn most_commands(frame: &UnitFrame) -> usize {
    let scenes = frame.sheets.iter().flat_map(|sheet| &sheet.scenes);
    let counts = scenes.map(|slot| SceneCmds::new(slot.scene.as_slice()).unwrap().count());
    counts.max().unwrap()
}

impl super::crew::Crew {
    /// Everything painted in the frame the crew looks at.
    pub(super) fn painted(&self) -> Vec<Mark> {
        marks(self.frame())
    }

    /// Where and how `text` is lettered, each time it is.
    pub(super) fn words(&self, text: &str) -> Vec<Mark> {
        let mut painted = self.painted();
        painted.retain(|mark| matches!(&mark.shape, Shape::Word(word) if word == text));
        painted
    }

    /// Whether `text` is lettered in `colour`.
    pub(super) fn reads(&self, text: &str, colour: Rgba8) -> bool {
        self.words(text).iter().any(|word| word.colour == colour)
    }

    /// What is painted in `colour` with a corner in `area`.
    pub(super) fn painted_in(&self, area: Rect, colour: Rgba8) -> Vec<Mark> {
        let mut painted = self.painted();
        painted.retain(|mark| mark.colour == colour && mark.at.iter().any(|at| area.contains(*at)));
        painted
    }
}
