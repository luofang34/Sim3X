//! The height of every word of every frame, and whether words run into each other.

mod crowding;
mod figures;
mod heights;
mod windows;

use std::io::Write as _;

use indicate_instrument_scene::{Cmd, FaceSlot, HAlign, LayerId, PaintMode, SceneCmds};
use sim_glass::{FaceId, Faces, Point, Rect, UnitFrame, is_rim, pt};

use super::album::SHOTS;
use super::crew::Crew;

/// A word of a frame.
#[derive(Debug, Clone)]
pub(super) struct Lettered {
    pub(super) text: String,
    face: FaceId,
    /// The height of its capitals.
    height: f32,
    /// What its capitals cover on the screen; nothing for a word that is turned.
    pub(super) over: Option<Rect>,
    /// The part of the screen it shows in.
    window: Rect,
    /// It belongs to the view outside, beneath every instrument.
    outside: bool,
}

/// What is painted that has to do with words, the lowest first.
#[derive(Debug, Clone)]
enum Painted {
    Word(Lettered),
    /// A surface that hides what lies beneath it: the box round what shows of it.
    Surface(Rect),
    /// The same of the view outside, which is the plate of no word of an instrument.
    Outside(Rect),
    /// A frame, which hides nothing.
    Frame(Rect),
}

/// Where a scene draws: its origin, how far it is turned, and its window.
#[derive(Debug, Clone, Copy)]
struct Pen {
    origin: Point,
    turned: f32,
    window: Rect,
}

impl Pen {
    /// The box round `points` where it shows.
    fn shown(&self, points: impl Iterator<Item = [f32; 2]>) -> Rect {
        let (sin, cos) = self.turned.sin_cos();
        let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for [x, y] in points {
            let at = [
                self.origin.x + x * cos - y * sin,
                self.origin.y + x * sin + y * cos,
            ];
            for axis in 0..2 {
                low[axis] = low[axis].min(at[axis]);
                high[axis] = high[axis].max(at[axis]);
            }
        }
        let around = Rect::new(low[0], low[1], high[0] - low[0], high[1] - low[1]);
        shared(around, self.window)
    }
}

/// What two boxes have in common, empty if they lie apart.
fn shared(one: Rect, other: Rect) -> Rect {
    let (left, top) = (one.x.max(other.x), one.y.max(other.y));
    let right = one.right().min(other.right());
    let bottom = one.bottom().min(other.bottom());
    Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
}

/// The words of `frame`, the lowest first.
pub(super) fn lettered(faces: &Faces, frame: &UnitFrame) -> Vec<Lettered> {
    let painted = painted(faces, frame).into_iter();
    let words = painted.filter_map(|item| match item {
        Painted::Word(word) => Some(word),
        Painted::Surface(_) | Painted::Outside(_) | Painted::Frame(_) => None,
    });
    words.collect()
}

/// The upright words of `frame` and what their capitals cover on the screen.
pub(super) fn covered(frame: &UnitFrame) -> Vec<(String, Rect)> {
    let words = lettered(&Faces::load().unwrap(), frame).into_iter();
    words
        .filter_map(|word| word.over.map(|over| (word.text, over)))
        .collect()
}

fn painted(faces: &Faces, frame: &UnitFrame) -> Vec<Painted> {
    let scenes = frame.sheets.iter().flat_map(|sheet| &sheet.scenes);
    scenes
        .flat_map(|slot| read(faces, &slot.scene, slot.rect))
        .collect()
}

/// What a shape that covers `over` is to the words; one that shows what is beneath it is
/// nothing, and neither is an outline outside, which an instrument may stand on.
fn shape(mode: PaintMode, [solid, outside]: [bool; 2], over: Rect) -> Option<Painted> {
    match mode {
        PaintMode::Stroke => (!outside).then_some(Painted::Frame(over)),
        _ if !solid => None,
        _ if outside => Some(Painted::Outside(over)),
        _ => Some(Painted::Surface(over)),
    }
}

fn read(faces: &Faces, scene: &[u8], at: Rect) -> Vec<Painted> {
    let mut pen = Pen {
        origin: pt(at.x, at.y),
        turned: 0.0,
        window: at,
    };
    let (mut face, mut saved, mut found) = (FaceSlot(0), Vec::new(), Vec::new());
    let (mut solid, mut outside) = (false, false);
    for command in SceneCmds::new(scene).unwrap() {
        match command.unwrap() {
            // The face and the paint come back with the place.
            Cmd::Save => saved.push((pen, face, solid)),
            Cmd::Restore => (pen, face, solid) = saved.pop().unwrap(),
            Cmd::Translate { x, y } => {
                let (sin, cos) = pen.turned.sin_cos();
                pen.origin.x += x * cos - y * sin;
                pen.origin.y += x * sin + y * cos;
            }
            Cmd::Rotate { radians } => pen.turned += radians,
            Cmd::ClipRect { x, y, w, h } if pen.turned == 0.0 => {
                let window = Rect::new(pen.origin.x + x, pen.origin.y + y, w, h);
                pen.window = shared(window, pen.window);
            }
            Cmd::BeginLayer { layer } => outside = layer == LayerId::Attitude,
            Cmd::FillColor { color } => solid = color.a > 180,
            Cmd::Rect { mode, x, y, w, h } => {
                let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
                found.extend(shape(
                    mode,
                    [solid, outside],
                    pen.shown(corners.into_iter()),
                ));
            }
            Cmd::Polygon { mode, points } => {
                found.extend(shape(mode, [solid, outside], pen.shown(points.iter())));
            }
            Cmd::Font { slot } => face = slot,
            // A rim is beneath the word it belongs to.
            Cmd::Text { .. } if is_rim(face) => {}
            Cmd::Text {
                x,
                y,
                size,
                anchor,
                text,
                ..
            } => {
                let face = FaceId::in_slot(face).unwrap();
                let wide = faces.width(face, size, text).unwrap();
                let left = match anchor.h {
                    HAlign::Left => x,
                    HAlign::Center => x - wide / 2.0,
                    HAlign::Right => x - wide,
                };
                let over = Rect::new(
                    pen.origin.x + left,
                    pen.origin.y + y - size / 2.0,
                    wide,
                    size,
                );
                let level = pen.turned.abs() < 1e-3;
                let middle = pen.window.contains(over.centre());
                if level && !middle {
                    continue;
                }
                found.push(Painted::Word(Lettered {
                    text: text.to_owned(),
                    face,
                    height: size,
                    over: level.then_some(over),
                    window: pen.window,
                    outside,
                }));
            }
            _ => {}
        }
    }
    found
}

#[test]
#[ignore = "writes a table of every word to measure by"]
fn write_lettering() {
    let mut out = std::fs::File::create(std::env::var_os("SIM3X_LETTERING").unwrap()).unwrap();
    let faces = Faces::load().unwrap();
    for (name, act) in SHOTS.concat() {
        let mut crew = Crew::aboard();
        act(&mut crew);
        crew.look();
        for word in lettered(&faces, crew.frame()) {
            let r = word.over.unwrap_or(Rect::new(-1.0, -1.0, 0.0, 0.0));
            let (face, height, text) = (word.face, word.height, word.text);
            let place = format!("{:.1}\t{:.1}\t{:.1}", r.x, r.y, r.w);
            writeln!(out, "{name}\t{height}\t{face:?}\t{place}\t{text}").unwrap();
        }
    }
}
