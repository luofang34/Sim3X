//! The pages for a frequency of the crew. What stands where is that of the figures in
//! 190-02766-02, "Create COM User Frequencies" and the two sections behind it.

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_second_radio::{EditorView, Field, Removal};

use super::FRAME;
use crate::faces::bold;

/// The strip at the top.
const TITLE: f32 = 19.0;
/// The room at each side of the fields, and between two lines of them.
const SIDE: f32 = 20.0;
const LINE: f32 = 34.0;
/// How wide the field of the figures at one side of the point is.
const FIGURES: f32 = 58.0;
/// How wide the place of a sign of the name is.
const SIGN: f32 = 20.0;

pub(super) fn draw(canvas: &mut Canvas<'_>, page: Rect, view: &EditorView) {
    match view {
        EditorView::Form { .. } => form(canvas, page, view),
        EditorView::RemoveOne { channel, marked } => {
            title(canvas, page, "Confirm Delete");
            let question = line(page, 0);
            canvas.fill(question, Theme::WHITE);
            let style = bold(PageCaps::VALUE, Theme::BLACK);
            let words = format!("Delete {channel}?");
            canvas.text_fitted(question.centre(), style, question.w - 8.0, &words);
            let [left, right] = halves(line(page, 1));
            for (place, name, button) in [
                (left, "Cancel", Removal::Cancel),
                (right, "Delete", Removal::Delete),
                (line(page, 2), "Delete All Frequencies", Removal::All),
            ] {
                self::button(canvas, place, name, (*marked == button, true));
            }
        }
        EditorView::RemoveAll { removes } => {
            let style = bold(PageCaps::ROW, Theme::WHITE);
            let middle = page.centre();
            for (words, y) in [("Delete all COM", 24.0), ("User Frequencies?", 46.0)] {
                canvas.text_fitted(pt(middle.x, page.y + y), style, page.w - 12.0, words);
            }
            let [left, right] = halves(line(page, 2));
            button(canvas, left, "Delete All", (*removes, true));
            button(canvas, right, "Cancel", (!*removes, true));
        }
    }
}

fn form(canvas: &mut Canvas<'_>, page: Rect, view: &EditorView) {
    let EditorView::Form {
        title,
        channel,
        name,
        cursor,
        fields,
        marked,
        is_ready,
    } = view
    else {
        return;
    };
    self::title(canvas, page, title);
    let figures = channel.to_string();
    let (before, behind) = figures.split_once('.').unwrap_or((&figures, ""));
    let first = line(page, 0);
    let middle = first.centre();
    let beside = FIGURES / 2.0 + 4.0;
    let style = bold(PageCaps::DIALLED, Theme::CYAN);
    for (x, text, field) in [
        (middle.x - beside, before, Field::Megahertz),
        (middle.x + beside, behind, Field::Kilohertz),
    ] {
        let place = Rect::centred(pt(x, middle.y), FIGURES, first.h);
        frame(canvas, place, *marked == field);
        canvas.text_fitted(place.centre(), style, place.w - 8.0, text);
    }
    canvas.disc(pt(middle.x, middle.y + 9.0), 1.8, Theme::CYAN);
    let second = line(page, 1);
    frame(canvas, second, *marked == Field::Name);
    self::name(canvas, second.centre(), name, *cursor);
    let third = line(page, 2);
    let [left, right] = halves(third);
    let has_delete = fields.contains(&Field::Delete);
    let save = if has_delete { left } else { third };
    button(canvas, save, "Save", (*marked == Field::Save, *is_ready));
    if has_delete {
        button(canvas, right, "Delete", (*marked == Field::Delete, true));
    }
}

/// The name in the middle of its field, or with a place for each sign while it is entered.
fn name(canvas: &mut Canvas<'_>, middle: Point, signs: &[char], cursor: Option<usize>) {
    let style = bold(PageCaps::VALUE, Theme::CYAN);
    if cursor.is_none() {
        let name: String = signs.iter().collect();
        if !name.trim().is_empty() {
            canvas.text_fitted(middle, style, 200.0, name.trim());
        }
        return;
    }
    let first = middle.x - SIGN * signs.len().saturating_sub(1) as f32 / 2.0;
    for (nth, sign) in signs.iter().enumerate() {
        let at = pt(first + SIGN * nth as f32, middle.y);
        let is_marked = cursor == Some(nth);
        if is_marked {
            canvas.fill(Rect::centred(at, SIGN - 1.0, 25.0), Theme::CYAN);
        }
        if *sign != ' ' {
            let ink = if is_marked { Theme::BLACK } else { Theme::CYAN };
            // The widest sign has room at this size, so that all of them have the same one.
            let style = bold(PageCaps::ROW, ink);
            canvas.text_fitted(at, style, SIGN - 2.0, sign.encode_utf8(&mut [0; 4]));
        }
    }
}

fn title(canvas: &mut Canvas<'_>, page: Rect, words: &str) {
    let at = pt(page.x + 5.0, page.y + TITLE / 2.0 - 0.5);
    let style = bold(PageCaps::LABEL, Theme::LABEL).left();
    canvas.text_fitted(at, style, page.w - 10.0, words);
}

/// The line `nth` of the fields, counted from zero.
fn line(page: Rect, nth: u8) -> Rect {
    let y = page.y + TITLE + 1.0 + LINE * f32::from(nth);
    Rect::new(page.x + SIDE, y, page.w - 2.0 * SIDE, LINE - 3.0)
}

/// `line` in two, with some room between them.
fn halves(line: Rect) -> [Rect; 2] {
    let wide = (line.w - 16.0) / 2.0;
    [line.x, line.right() - wide].map(|x| Rect::new(x, line.y, wide, line.h))
}

fn frame(canvas: &mut Canvas<'_>, place: Rect, is_marked: bool) {
    let ink = if is_marked {
        Theme::CYAN
    } else {
        Theme::DISABLED
    };
    canvas.rounded(place, 3.0, Some(Theme::BLACK), Some((FRAME, ink)));
}

/// A button, marked or not. The words of one that does nothing now are grey.
fn button(canvas: &mut Canvas<'_>, place: Rect, name: &str, (is_marked, does_work): (bool, bool)) {
    frame(canvas, place, is_marked);
    let ink = if does_work {
        Theme::WHITE
    } else {
        Theme::DISABLED
    };
    let style = bold(PageCaps::TITLE, ink);
    canvas.text_fitted(place.centre(), style, place.w - 10.0, name);
}
