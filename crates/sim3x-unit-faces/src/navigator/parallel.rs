//! The page for a course beside the plan (sec. 4.3.5).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{ParallelTouch, ParallelView, PlanTouch, Touch};

use super::keys::{Key, Look};
use crate::faces::bold;

/// The page, its two keys, and the line over its state (fig. 4-51).
const PAGE: Rect = Rect::new(78.0, 6.0, 392.0, 240.0);
const TITLE: Point = pt(290.0, 22.0);
const SIGN: Point = pt(188.0, 22.0);
const KEYS: Rect = Rect::new(92.0, 42.0, 364.0, 72.0);
const RULE: f32 = 134.0;
const LEFT: f32 = 98.0;
const STATE: f32 = 158.0;
const WORDS: f32 = 188.0;

pub(super) fn keys(page: &ParallelView) -> Vec<Key> {
    let values = [
        page.track.side.as_str().to_owned(),
        format!("{} NM", page.track.miles),
    ];
    let touches = [ParallelTouch::Side, ParallelTouch::Miles];
    let all = ParallelView::KEYS.into_iter().zip(values).zip(touches);
    all.enumerate()
        .map(|(nth, ((name, value), touch))| {
            let look = Look::Value(name.to_owned(), value);
            let place = KEYS.cell([2, 1], [nth, 0], 22.0);
            Key::new(place, look, Touch::Plan(PlanTouch::Parallel(touch)))
        })
        .collect()
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &ParallelView) {
    canvas.rounded(PAGE, 8.0, Some(Theme::BLACK), Some((2.0, Theme::EDGE)));
    sign(canvas, SIGN);
    let title = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(TITLE, title, 180.0, ParallelView::TITLE);
    let ends = [pt(LEFT, RULE), pt(KEYS.right(), RULE)];
    canvas.path(&ends, 1.5, Theme::RULE);
    let label = bold(PageCaps::LABEL, Theme::LABEL).left();
    canvas.text(pt(LEFT, STATE), label, ParallelView::STATE);
    let words = bold(PageCaps::ROW, Theme::WHITE).left();
    canvas.text_fitted(pt(LEFT, WORDS), words, 350.0, page.state());
}

/// The sign of such a course: an aircraft under the line of the plan.
pub(super) fn sign(canvas: &mut Canvas<'_>, at: Point) {
    let above = at.y - 7.0;
    canvas.disc(pt(at.x - 20.0, above), 3.5, Theme::MAGENTA);
    let plan = [pt(at.x - 20.0, above), pt(at.x + 20.0, above)];
    canvas.path(&plan, 2.0, Theme::MAGENTA);
    let below = at.y + 6.0;
    let strokes = [
        [pt(at.x - 12.0, below), pt(at.x + 14.0, below)],
        [pt(at.x + 5.0, below - 8.0), pt(at.x + 5.0, below + 8.0)],
        [pt(at.x - 9.0, below - 4.0), pt(at.x - 9.0, below + 4.0)],
    ];
    for stroke in strokes {
        canvas.path(&stroke, 2.0, Theme::WHITE);
    }
}
