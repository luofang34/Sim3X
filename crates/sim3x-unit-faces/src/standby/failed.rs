//! The fields whose values are lost (sec. 1.4.1): dark red, with a cross and the name.

use glass_instruments::CrossedOut;
use sim_glass::{Canvas, Point, Rect, Rgba8, Theme, pt};

use crate::faces::bold;

use super::{AIRSPEED, ALTITUDE, CENTRE, HEADING};

/// How far apart the letters down a tape stand, and how high they are.
const DOWN: f32 = 42.0;
const LETTER: f32 = 27.0;
/// Where the first letters of the two words stand.
const FIRST: [f32; 2] = [74.0, 156.0];
/// The field of the attitude.
const ATTITUDE: Rect = Rect::new(174.0, 94.0, 292.0, 292.0);

/// The look of such a field with lines of this width.
const fn look(width: f32) -> CrossedOut {
    CrossedOut {
        tint: Rgba8::rgb(55, 18, 21),
        cross: Theme::RED,
        width,
    }
}

/// The airspeed.
pub(super) fn airspeed(canvas: &mut Canvas<'_>) {
    tape(canvas, AIRSPEED, [40.0, 92.0], "AIRSPEED");
}

/// The altitude, and the vertical speed with it.
pub(super) fn altitude(canvas: &mut Canvas<'_>) {
    tape(canvas, ALTITUDE, [520.0, 588.0], "ALTITUDE");
}

/// A tape with its `name` down one column and that it has failed down the other.
fn tape(canvas: &mut Canvas<'_>, field: Rect, columns: [f32; 2], name: &str) {
    let look = look(14.0);
    look.field(canvas, field);
    let cross = Rect::new(field.x + 14.0, 20.0, field.w - 28.0, field.h - 40.0);
    look.cross(canvas, cross);
    let style = bold(LETTER, Theme::YELLOW);
    for ((x, first), word) in columns.into_iter().zip(FIRST).zip([name, "FAIL"]) {
        let mut y = first;
        for letter in word.chars() {
            canvas.text(pt(x, y), style, letter.encode_utf8(&mut [0; 4]));
            y += DOWN;
        }
    }
}

/// The attitude, over the symbol of the aircraft.
pub(super) fn attitude(canvas: &mut Canvas<'_>) {
    let look = look(18.0);
    look.field(canvas, ATTITUDE);
    super::symbol::aircraft(canvas);
    look.cross(canvas, ATTITUDE.inset(20.0));
    let style = bold(28.0, Theme::YELLOW);
    canvas.text(pt(CENTRE.x, 130.0), style, "ATTITUDE");
    canvas.text(pt(CENTRE.x, 180.0), style, "FAIL");
}

/// The heading.
pub(super) fn heading(canvas: &mut Canvas<'_>) {
    word(canvas, HEADING, HEADING.centre(), 19.0, "HEADING FAIL");
}

/// A field no higher than a line, with the word at `at` that says what is lost.
pub(super) fn word(canvas: &mut Canvas<'_>, field: Rect, at: Point, size: f32, word: &str) {
    let look = look(7.0);
    look.field(canvas, field);
    let cross = Rect::new(
        field.x + 10.0,
        field.y + 8.0,
        field.w - 20.0,
        field.h - 16.0,
    );
    look.cross(canvas, cross);
    canvas.text(at, bold(size, Theme::YELLOW), word);
}
