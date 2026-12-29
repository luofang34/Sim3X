//! The search for a frequency, on the open page.
//!
//! What stands where is that of the figures in 190-02766-02, "Search Results" and "Multiple
//! Frequencies". Where a single frequency of a station stands, and how a name is entered, is
//! assumed.

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_second_radio::{Head, Ink, SearchView, Shown};

use super::page::lines;
use super::{FRAME, colour};
use crate::faces::bold;

/// The strip at the top, and the one of the list below it.
const TITLE: f32 = 19.0;
const HEAD: f32 = 26.0;
/// The room for an arrow at each side.
const ARROW: f32 = 16.0;
/// From the edge of the window to what stands in it.
const EDGE: f32 = 8.0;
/// How wide the place of a sign is.
const SIGN: f32 = 26.0;
/// How wide the way to a station is, and a frequency at the foot of the window.
const WAY: f32 = 86.0;
const BESIDE: f32 = 66.0;
/// How wide a line of the reason is why nothing stands there: no number is parted from its unit.
const REASON: f32 = 165.0;

pub(super) fn draw(canvas: &mut Canvas<'_>, page: Rect, view: &SearchView) {
    let label = bold(PageCaps::LABEL, Theme::LABEL);
    let y = page.y + TITLE / 2.0 - 0.5;
    canvas.text_fitted(pt(page.x + 5.0, y), label.left(), 170.0, view.title);
    if let Some([place, count]) = view.place {
        let at = pt(page.right() - 5.0, y);
        canvas.text_fitted(at, label.right(), 70.0, &format!("{place} of {count}"));
    }
    let across = Rect::new(page.x + ARROW, page.y + TITLE, page.w - 2.0 * ARROW, HEAD);
    match view.head {
        Head::Category { name, has_more } => {
            canvas.shade(across, Theme::LIT_TOP, Theme::LIT_BOTTOM);
            let style = bold(PageCaps::TITLE, Theme::WHITE);
            canvas.text_fitted(across.centre(), style, across.w - 8.0, name);
            arrows(canvas, across, has_more);
        }
        Head::Station(station) => {
            let style = bold(PageCaps::VALUE, Theme::WHITE);
            canvas.text_fitted(across.centre(), style, across.w - 8.0, station.as_str());
        }
    }
    let top = across.bottom() + 2.0;
    let window = Rect::new(across.x, top, across.w, page.bottom() - 2.0 - top);
    let is_selectable = !matches!(view.shown, Shown::Nothing | Shown::Why(_));
    let ink = if is_selectable {
        Theme::CYAN
    } else {
        Theme::DISABLED
    };
    canvas.frame(window, FRAME, ink);
    let has_more = view.place.map(|[place, count]| [place > 1, place < count]);
    arrows(canvas, window, has_more.unwrap_or_default());
    self::shown(canvas, window, &view.shown);
}

/// Arrows at both sides of `beside`, where the knob leads further.
fn arrows(canvas: &mut Canvas<'_>, beside: Rect, [is_before, is_after]: [bool; 2]) {
    let y = beside.centre().y;
    let mut arrow = |foot: f32, tip: f32| {
        let shape = [pt(foot, y - 9.0), pt(tip, y), pt(foot, y + 9.0)];
        canvas.polygon(&shape, Theme::CYAN);
    };
    if is_before {
        arrow(beside.x - 4.0, beside.x - 11.0);
    }
    if is_after {
        arrow(beside.right() + 4.0, beside.right() + 11.0);
    }
}

fn shown(canvas: &mut Canvas<'_>, window: Rect, shown: &Shown) {
    let middle = window.centre();
    let [upper, lower] = [middle.y - 12.0, middle.y + 21.0];
    let room = window.w - 2.0 * EDGE;
    match shown {
        Shown::Nothing => {}
        Shown::New => {
            let style = bold(PageCaps::VALUE, Theme::WHITE);
            canvas.text_fitted(pt(middle.x, middle.y - 11.0), style, room, "New frequency");
            let style = bold(PageCaps::LABEL, Theme::LABEL);
            canvas.text_fitted(pt(middle.x, middle.y + 14.0), style, room, "Push to add");
        }
        Shown::Why(words) => {
            let style = bold(PageCaps::TITLE, Theme::WHITE);
            let lines = lines(canvas, style, REASON, words);
            let first = middle.y - 11.0 * lines.len().saturating_sub(1) as f32;
            for (nth, line) in lines.iter().enumerate() {
                canvas.text(pt(middle.x, first + 22.0 * nth as f32), style, line);
            }
        }
        Shown::Ident { signs, cursor } => ident(canvas, middle, signs, *cursor),
        Shown::Frequency { frequency, name } => {
            let style = bold(PageCaps::FIGURE, Theme::CYAN);
            let value = frequency.to_string();
            let y = if name.is_empty() { middle.y } else { upper };
            canvas.text_fitted(pt(middle.x, y), style, room, &value);
            let style = bold(PageCaps::TITLE, Theme::WHITE);
            canvas.text_fitted(pt(middle.x, lower), style, room, name.as_str());
        }
        Shown::Station {
            station,
            name,
            distance,
            bearing,
            frequency,
        } => {
            let left = window.x + EDGE;
            let right = window.right() - EDGE;
            let style = bold(PageCaps::KEY, Theme::CYAN).left();
            canvas.text_fitted(pt(left, upper), style, room - WAY, station.as_str());
            if let Some(distance) = distance {
                let miles = format!("{:.1}", distance.value.number);
                let unit = distance.value.unit.sign();
                let at = pt(right, window.y + 14.0);
                measured(
                    canvas,
                    at,
                    distance.ink,
                    (&miles, false),
                    (unit, distance.ink),
                );
            }
            if let Some(bearing) = bearing {
                let degrees = format!("{:03}", bearing.value);
                let at = pt(right, window.y + 34.0);
                measured(canvas, at, bearing.ink, (&degrees, true), ("TO", Ink::Grey));
            }
            let beside = if frequency.is_some() { BESIDE } else { 0.0 };
            let style = bold(PageCaps::LABEL, Theme::WHITE);
            let room = room - beside - 4.0;
            canvas.text_fitted(pt(left, lower), style.left(), room, name.as_str());
            if let Some(frequency) = frequency {
                let value = frequency.to_string();
                canvas.text_fitted(pt(right, lower), style.right(), BESIDE - 4.0, &value);
            }
        }
    }
}

/// A number with what it is counted in, which ends at `at`. One in degrees has their sign.
fn measured(
    canvas: &mut Canvas<'_>,
    at: Point,
    ink: Ink,
    (number, is_degrees): (&str, bool),
    (unit, of): (&str, Ink),
) {
    let style = bold(PageCaps::UNIT, colour(of)).right();
    canvas.text(at, style, unit);
    let mut right = at.x - canvas.width(style, unit) - 4.0;
    if is_degrees {
        canvas.ring(pt(right - 3.0, at.y - 4.5), 2.0, 1.2, colour(ink));
        right -= 7.0;
    }
    let style = bold(PageCaps::TITLE, colour(ink)).right();
    canvas.text_fitted(pt(right, at.y), style, WAY - 28.0, number);
}

/// The places for the signs of a name, each with a line at its foot; the one that is being
/// changed is filled.
fn ident(canvas: &mut Canvas<'_>, middle: Point, signs: &[char], cursor: Option<usize>) {
    let first = middle.x - SIGN * signs.len().saturating_sub(1) as f32 / 2.0;
    for (nth, sign) in signs.iter().enumerate() {
        let at = pt(first + SIGN * nth as f32, middle.y);
        let is_marked = cursor == Some(nth);
        let place = Rect::centred(at, SIGN - 4.0, 34.0);
        let ink = if is_marked {
            canvas.fill(place, Theme::CYAN);
            Theme::BLACK
        } else {
            let foot = place.bottom() - 1.0;
            canvas.line(
                pt(place.x, foot),
                pt(place.right(), foot),
                1.5,
                Theme::WHITE,
            );
            Theme::CYAN
        };
        if *sign != ' ' {
            let style = bold(PageCaps::DIALLED, ink);
            canvas.text_fitted(at, style, SIGN - 6.0, sign.encode_utf8(&mut [0; 4]));
        }
    }
}
