//! What the crew enters, in the gray field over a keypad or a keyboard (fig. 1-13, 1-15, 1-26 to
//! 1-28, 3-5, 3-21, 3-22, 4-16, 5-2, 7-25, 14-6 to 14-8, 14-18 to 14-20, 14-29 to 14-32, 14-41 to
//! 14-46, 15-27, 15-36, 15-38 and 15-45).
//!
//! A number stands there with all of its places. What was there before is lit as a whole with its
//! unit, and goes with the first figure. From then on what the crew typed is told from what it did
//! not, and the place it is at is lit. In fig. 5-2 and 15-38 the unit is not lit with the whole
//! number, but 'Cancel' beside them tells that it is not the one from before any more.

use sim_glass::{Align, Canvas, PageCaps, Rect, Rgba8, Text, Theme, pt};
use sim3x_navigator::{NameEntry, NumberEntry};

use super::measured::{DASH, of_dashes, split_unit};
use crate::faces::bold;

/// How far letters keep from the ends of the field, and the lit ground from its edges.
const WITHIN: f32 = 8.0;
const EDGE: f32 = 4.0;
/// How wide the lit place is behind a name that has no room for another sign (fig. 7-25).
const BEHIND: f32 = 4.0;

/// How a sign stands in the field. Without an ink it only keeps its room.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    is_lit: bool,
    ink: Option<Rgba8>,
}

impl Look {
    const TYPED: Self = Self {
        is_lit: false,
        ink: Some(Theme::CYAN),
    };
    /// What would be taken though the crew did not type it.
    const LEFT: Self = Self {
        is_lit: false,
        ink: Some(Theme::BENEATH),
    };
    const LIT: Self = Self {
        is_lit: true,
        ink: Some(Theme::BLACK),
    };

    const fn without_ink(self) -> Self {
        Self { ink: None, ..self }
    }
}

/// What stands before the figures of a number and behind them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Around<'a> {
    before: &'a str,
    behind: &'a str,
    has_zeros: bool,
}

impl<'a> Around<'a> {
    /// The unit, with its space.
    pub(super) const fn unit(behind: &'a str) -> Self {
        Self {
            before: "",
            behind,
            has_zeros: true,
        }
    }

    pub(super) const fn after(self, before: &'a str) -> Self {
        Self { before, ..self }
    }

    /// The places before the number stay empty, as those of an amount of fuel do (fig. 1-13 and
    /// 1-15).
    pub(super) const fn without_zeros(self) -> Self {
        Self {
            has_zeros: false,
            ..self
        }
    }
}

/// The field itself.
pub(super) fn ground(canvas: &mut Canvas<'_>, place: Rect) {
    canvas.fill(place, Theme::EDGE_WITHIN);
}

pub(super) fn number(canvas: &mut Canvas<'_>, place: Rect, entry: &NumberEntry, around: Around) {
    ground(canvas, place);
    let row = figures(entry);
    let whole = row
        .chars()
        .take_while(|sign| *sign != '.')
        .filter(char::is_ascii_digit)
        .count();
    let filled = entry.filled().map(|filled| {
        let [before, after] = filled.map(|count| count as usize);
        [whole.saturating_sub(before), whole + after]
    });
    let mut signs = marked(&row, filled, whole.saturating_sub(1));
    if !around.has_zeros {
        let first = filled.map_or(whole, |[first, _]| first);
        let zeros = signs.iter_mut().take_while(|(sign, _)| *sign == '0');
        for (_, look) in zeros.take(first.min(whole.saturating_sub(1))) {
            *look = look.without_ink();
        }
    }
    let look = if filled.is_none() {
        Look::LIT
    } else {
        Look::TYPED
    };
    let before = around.before.chars().map(|sign| (sign, look));
    let signs: Vec<_> = before.chain(signs).collect();
    stand(canvas, place, Align::Centre, &signs, (around.behind, look));
}

/// A frequency as it is `written`, of which the crew has `filled` so many figures.
pub(super) fn frequency(
    canvas: &mut Canvas<'_>,
    place: Rect,
    written: &str,
    filled: Option<usize>,
) {
    ground(canvas, place);
    let signs = marked(written, filled.map(|filled| [0, filled]), 0);
    stand(canvas, place, Align::Centre, &signs, NOTHING);
}

/// A name, and dark behind it the `rest` of one that begins so.
pub(super) fn name<const N: usize>(
    canvas: &mut Canvas<'_>,
    place: Rect,
    entry: &NameEntry<N>,
    rest: &str,
) {
    let text = entry.text();
    let is_waiting = !entry.is_changed();
    let look = if is_waiting { Look::LIT } else { Look::TYPED };
    let typed = text.as_str().chars().map(|sign| (sign, look));
    let mut signs: Vec<_> = typed.collect();
    let count = signs.len();
    let empty = if is_waiting && count == 0 {
        Look::LIT
    } else {
        Look::TYPED
    };
    signs.extend(rest.chars().map(|sign| (sign, Look::LEFT)));
    let blanks = N.saturating_sub(signs.len());
    signs.extend(std::iter::repeat_n((DASH, empty), blanks));
    if !is_waiting && let Some((_, look)) = signs.get_mut(count) {
        *look = Look::LIT;
    }
    let end = stand(canvas, place, Align::Left, &signs, NOTHING);
    if !is_waiting && count == signs.len() {
        canvas.fill(lit(place, end, BEHIND), Theme::CYAN);
    }
}

/// The figures of a number in all of its places, those of a time in pairs.
fn figures(entry: &NumberEntry) -> String {
    let [whole, after] = entry.places().map(|places| places as usize);
    let value = entry.value().unwrap_or(0.0);
    let wide = if after > 0 { whole + 1 + after } else { whole };
    let row = format!("{value:0wide$.after$}");
    if !entry.is_time() {
        return row;
    }
    let mut pairs = String::new();
    for (nth, figure) in row.chars().enumerate() {
        if nth > 0 && nth % 2 == 0 {
            pairs.push(':');
        }
        pairs.push(figure);
    }
    pairs
}

/// The signs of `row`, of whose figures the crew has typed those from the first of `filled` up to
/// the second. The last of them is lit, or the one at `begins` before there is any. With none
/// `filled` all are lit.
fn marked(row: &str, filled: Option<[usize; 2]>, begins: usize) -> Vec<(char, Look)> {
    let Some([from, to]) = filled else {
        return row.chars().map(|sign| (sign, Look::LIT)).collect();
    };
    let is_typed = |nth: usize| (from..to).contains(&nth);
    let at = if from < to { to - 1 } else { begins };
    let mut nth = 0;
    let mark = |sign: char| {
        let is_place = sign.is_ascii_digit() || sign == DASH;
        let look = if is_place && nth == at {
            Look::LIT
        } else if is_typed(nth) && (is_place || nth > 0 && is_typed(nth - 1)) || sign == DASH {
            Look::TYPED
        } else {
            Look::LEFT
        };
        nth += usize::from(is_place);
        (sign, look)
    };
    row.chars().map(mark).collect()
}

/// What stands behind a name or a frequency.
const NOTHING: (&str, Look) = ("", Look::TYPED);

/// Letters `signs` with the unit `behind` them, and tells where they end.
fn stand(
    canvas: &mut Canvas<'_>,
    place: Rect,
    align: Align,
    signs: &[(char, Look)],
    (behind, of_unit): (&str, Look),
) -> f32 {
    let all: String = signs.iter().map(|(sign, _)| *sign).collect();
    let style = bold(PageCaps::VALUE, Theme::CYAN);
    let style = canvas.fitting(style, place.w - 2.0 * WITHIN, &format!("{all}{behind}"));
    let dash = of_dashes(canvas, style);
    let mut runs: Vec<(Text, Look, String)> = Vec::new();
    for (sign, look) in signs {
        let style = if *sign == DASH { dash } else { style };
        match runs.last_mut() {
            Some((of, like, words)) if (*of, *like) == (style, *look) => words.push(*sign),
            _ => runs.push((style, *look, sign.to_string())),
        }
    }
    let [degrees, unit] = split_unit(style, behind);
    runs.extend([degrees, unit].map(|(style, words)| (style, of_unit, words.to_owned())));
    let widths: Vec<f32> = runs
        .iter()
        .map(|(style, _, words)| canvas.width(*style, words))
        .collect();
    let mut x = match align {
        Align::Left => place.x + WITHIN,
        _ => place.centre().x - widths.iter().sum::<f32>() / 2.0,
    };
    let from = x;
    // The grounds first, and as one what is lit side by side: two would show a seam.
    let mut ground: Option<Rect> = None;
    for ((_, look, _), width) in runs.iter().zip(&widths) {
        if look.is_lit {
            let began = ground.map_or(x, |it| it.x);
            ground = Some(lit(place, began, x + width - began));
        } else if let Some(whole) = ground.take() {
            canvas.fill(whole, Theme::CYAN);
        }
        x += width;
    }
    if let Some(whole) = ground {
        canvas.fill(whole, Theme::CYAN);
    }
    let end = x;
    x = from;
    for ((letters, look, words), width) in runs.iter().zip(&widths) {
        if let Some(ink) = look.ink {
            let y = place.centre().y + (style.size - letters.size) / 2.0;
            canvas.text(pt(x, y), letters.coloured(ink).left(), words);
        }
        x += width;
    }
    end
}

/// The lit ground of what begins at `x` and is so `wide`.
const fn lit(place: Rect, x: f32, wide: f32) -> Rect {
    Rect::new(x, place.y + EDGE, wide, place.h - 2.0 * EDGE)
}
