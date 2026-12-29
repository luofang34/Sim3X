//! The pages of lines, as in the figures of 190-02766-02, "Customize Unit Settings", "View
//! System Information" and the like.

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_second_radio::{Fact, SheetView};

use super::{FRAME, RULE};
use crate::faces::bold;

/// The strip at the top with the name of the page.
const TITLE: f32 = 19.0;
/// The room that a line has at most.
const LINE: f32 = 34.0;
/// From the edge of the page to what stands on it.
const EDGE: f32 = 6.0;
/// How wide the name of a line is, and the field of what can be changed.
const NAME: f32 = 104.0;

pub(super) fn draw(canvas: &mut Canvas<'_>, page: Rect, view: &SheetView) {
    let at = pt(page.x + EDGE, page.y + TITLE / 2.0 - 1.5);
    let style = bold(PageCaps::LABEL, Theme::WHITE).left();
    canvas.text_fitted(at, style, page.w - 2.0 * EDGE, view.sheet.as_str());
    let lines = view.lines.iter().flatten();
    let top = page.y + TITLE;
    let tall = ((page.h - TITLE) / lines.clone().count().max(1) as f32).min(LINE);
    for (nth, (line, fact)) in lines.enumerate() {
        let place = Rect::new(page.x, top + tall * nth as f32, page.w, tall);
        canvas.line(
            pt(place.x, place.y),
            pt(place.right(), place.y),
            RULE,
            Theme::RULE,
        );
        let y = place.centre().y;
        let style = bold(PageCaps::LABEL, Theme::LABEL).left();
        canvas.text_fitted(pt(place.x + EDGE, y), style, NAME, line.as_str());
        let field = Rect::new(
            place.x + NAME + 2.0 * EDGE,
            place.y + 3.0,
            place.w - NAME - 3.0 * EDGE,
            tall - 5.0,
        );
        let words = fact.map(words);
        if line.can_change() {
            let is_marked = view.marked == Some(*line);
            let ink = if is_marked {
                Theme::CYAN
            } else {
                Theme::DISABLED
            };
            canvas.rounded(field, 3.0, None, Some((FRAME, ink)));
            let style = bold(PageCaps::LABEL, Theme::CYAN);
            let words = words.unwrap_or_default();
            canvas.text_fitted(field.centre(), style, field.w - 10.0, &words);
        } else {
            let ink = if words.is_some() {
                Theme::WHITE
            } else {
                Theme::DISABLED
            };
            let words = words.unwrap_or_else(|| "---".to_owned());
            let style = bold(PageCaps::LABEL, ink).right();
            canvas.text_fitted(pt(field.right() - 4.0, y), style, field.w - 8.0, &words);
        }
    }
}

fn words(fact: Fact) -> String {
    match fact {
        Fact::Word(word) => word.to_owned(),
        Fact::Told(text) => text.as_str().to_owned(),
        Fact::Level(percent) => format!("{}%", percent.get()),
        Fact::Offset(offset) => match offset.get() {
            0 => "0%".to_owned(),
            offset => format!("{offset:+}%"),
        },
        Fact::Watts(watts) => format!("{watts} W"),
    }
}
