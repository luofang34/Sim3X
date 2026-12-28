//! The bar at the foot, which names what the knobs do.

use sim_glass::{Align, Canvas, FaceId, PageCaps, Point, Rect, Text, Theme, polar, pt};
use sim3x_second_radio::{Bar, Focus, Turn, Words};

/// What the words stand in.
const WORDS: Text = Text::new(FaceId::Condensed, PageCaps::SMALL, Theme::WHITE);
/// How wide the sign before a word is with the room behind it, and the room behind a word.
const SIGN: f32 = 14.0;
const BEHIND: f32 = 8.0;
/// The bars that mark which function has the knob: their size and the room between two.
const MARK: [f32; 2] = [14.0, 4.0];
const BETWEEN: f32 = 4.0;

/// What stands before a word.
#[derive(Clone, Copy)]
enum Sign {
    /// The knob turns, or both its parts.
    Turned,
    /// Its outer part.
    Outer,
    /// Its inner part.
    Inner,
    /// It is pushed.
    Pushed,
}

pub(super) fn draw(canvas: &mut Canvas<'_>, place: Rect, bar: &Bar) {
    let y = place.centre().y;
    if let Some(small) = bar.small {
        stands(canvas, pt(place.x + 6.0, y), Align::Left, small);
    }
    if let Some(double) = bar.double {
        stands(canvas, pt(place.right() - 6.0, y), Align::Right, double);
    }
    if let Some(focus) = bar.locator {
        locator(canvas, pt(place.centre().x - 20.0, y), focus);
    }
    if bar.has_camera {
        camera(canvas, pt(place.centre().x - 60.0, y));
    }
}

/// The words of one knob with their signs, beginning at `at` or ending there.
fn stands(canvas: &mut Canvas<'_>, at: Point, align: Align, words: Words) {
    let parts: Vec<(Sign, &str)> = match words {
        Words::Hold(what) => vec![(Sign::Pushed, what)],
        Words::Does { turn, push } => {
            let turns = match turn {
                Turn::Whole(what) => vec![(Sign::Turned, what)],
                Turn::Each { outer, inner } => vec![(Sign::Outer, outer), (Sign::Inner, inner)],
            };
            let push = push.map(|what| (Sign::Pushed, what));
            turns.into_iter().chain(push).collect()
        }
    };
    let widths: Vec<f32> = parts
        .iter()
        .map(|(_, what)| SIGN + canvas.width(WORDS, what))
        .collect();
    let between = BEHIND * widths.len().saturating_sub(1) as f32;
    let mut x = match align {
        Align::Right => at.x - widths.iter().sum::<f32>() - between,
        _ => at.x,
    };
    for ((sign, what), width) in parts.into_iter().zip(widths) {
        self::sign(canvas, pt(x + 5.0, at.y), sign);
        canvas.text(pt(x + SIGN, at.y), WORDS.left(), what);
        x += width + BEHIND;
    }
}

/// The signs, seen on the face of a knob. Their shapes are assumed.
fn sign(canvas: &mut Canvas<'_>, at: Point, sign: Sign) {
    const TURN: [f32; 2] = [-2.4, 4.8];
    let white = Theme::WHITE;
    match sign {
        Sign::Turned | Sign::Outer => {
            canvas.arc(at, 4.5, TURN, 1.4, white);
            let tip = polar(at, 4.5, 2.4);
            canvas.disc(tip, 1.6, white);
            if matches!(sign, Sign::Turned) {
                canvas.disc(at, 1.4, white);
            }
        }
        Sign::Inner => {
            canvas.arc(at, 2.6, TURN, 1.4, white);
            canvas.disc(polar(at, 2.6, 2.4), 1.4, white);
        }
        Sign::Pushed => {
            canvas.ring(at, 4.5, 1.2, white);
            canvas.disc(at, 2.4, white);
        }
    }
}

/// Three bars side by side, of which the one of `focus` is lit. That they stand in the middle, in
/// the order in which the knob goes through them, is assumed.
fn locator(canvas: &mut Canvas<'_>, at: Point, focus: Focus) {
    let order = [Focus::Com, Focus::Function, Focus::Nav];
    let step = MARK[0] + BETWEEN;
    for (nth, function) in order.into_iter().enumerate() {
        let lit = if function == focus {
            Theme::CYAN
        } else {
            Theme::DISABLED
        };
        let middle = pt(at.x + step * (nth as f32 - 1.0), at.y);
        canvas.fill(Rect::centred(middle, MARK[0], MARK[1]), lit);
    }
}

/// The sign that a picture was written: a camera.
fn camera(canvas: &mut Canvas<'_>, at: Point) {
    canvas.fill(Rect::centred(at, 16.0, 10.0), Theme::WHITE);
    canvas.fill(Rect::centred(pt(at.x, at.y - 6.0), 6.0, 3.0), Theme::WHITE);
    canvas.disc(at, 3.2, Theme::BLACK);
}
