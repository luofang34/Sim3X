//! The timer.

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_second_radio::{Ink, Part, TimerView};

use super::{colour, window};
use crate::faces::bold;

/// The strip with the sign for the type, at the left.
const TYPE: f32 = 38.0;
/// How wide the place of a figure is, and that of a colon.
const FIGURE: f32 = 21.0;
const COLON: f32 = 10.0;
/// The field behind a figure that is set.
const TALL: f32 = 26.0;

pub(super) fn draw(canvas: &mut Canvas<'_>, place: Rect, view: &TimerView) {
    window(canvas, place, view.look);
    let middle = place.centre().y;
    let style = bold(PageCaps::SMALL, colour(view.count.ink)).left();
    for (word, down) in view.count.value.split(' ').zip([-7.5, 7.5]) {
        canvas.text(pt(place.x + 7.0, middle + down), style, word);
    }
    if view.is_dark {
        return;
    }
    let reading = view.reading.value;
    let parts = [
        (Part::Hours, reading.hours),
        (Part::Minutes, reading.minutes),
        (Part::Seconds, reading.seconds),
    ];
    let wide = 6.0 * FIGURE + 2.0 * COLON;
    let left = place.right() - 10.0 - wide;
    if reading.is_over {
        let field = Rect::new(
            place.x + TYPE,
            middle - TALL / 2.0,
            place.right() - 6.0 - place.x - TYPE,
            TALL,
        );
        canvas.fill(field, Theme::WHITE);
    }
    let ink = colour(view.reading.ink);
    if reading.is_over {
        canvas.fill(Rect::centred(pt(left - 7.0, middle), 7.0, 2.5), ink);
    }
    // Each figure has a place of its own, so that the others stand still when one changes.
    let mut x = left;
    for (nth, (part, value)) in parts.into_iter().enumerate() {
        if nth > 0 {
            canvas.text(pt(x + COLON / 2.0, middle), bold(PageCaps::KEY, ink), ":");
            x += COLON;
        }
        let is_set = view.cursor == Some(part);
        for (figure, is_last) in [(value / 10, false), (value % 10, true)] {
            let at = pt(x + FIGURE / 2.0, middle);
            let is_marked = is_set && is_last;
            if is_marked {
                canvas.fill(Rect::centred(at, FIGURE, TALL), colour(Ink::Cyan));
            }
            let ink = if is_marked { Theme::BLACK } else { ink };
            canvas.text(at, bold(PageCaps::KEY, ink), &figure.to_string());
            x += FIGURE;
        }
    }
}
