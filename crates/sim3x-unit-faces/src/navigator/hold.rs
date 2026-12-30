//! The page for a hold (sec. 4.2.3.1 and 5.8).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_lines::Miles;
use sim3x_navigator::{HoldAt, HoldNumber, HoldTouch, HoldView, PlanTouch, Touch};

use super::keys::{Key, Look};
use super::writing::sixties;
use crate::faces::bold;

/// The page, its keys in three rows, and the words beside the last (fig. 4-30).
const PAGE: Rect = Rect::new(78.0, 6.0, 392.0, 240.0);
const TITLE: Point = pt(290.0, 22.0);
const SIGN: Point = pt(170.0, 22.0);
const KEYS: Rect = Rect::new(84.0, 40.0, 380.0, 200.0);
const GAP: f32 = 8.0;

fn key(column: usize, row: usize) -> Rect {
    KEYS.cell([3, 3], [column, row], GAP)
}

pub(super) fn keys(view: &HoldView) -> Vec<Key> {
    let touch = |touch| Touch::Plan(PlanTouch::Hold(touch));
    let number = |place, number: HoldNumber| {
        let look = Look::Value(number.as_str().to_owned(), written(view, number));
        Key::new(place, look, touch(HoldTouch::Number(number)))
    };
    let choice = |place, name: &str, value: &str, by| {
        let look = Look::Value(name.to_owned(), value.to_owned());
        Key::new(place, look, touch(by))
    };
    let page = &view.page;
    vec![
        number(key(0, 0), HoldNumber::Course),
        choice(key(1, 0), HoldView::WAY, page.way.as_str(), HoldTouch::Way),
        choice(key(2, 0), HoldView::TURN, view.turn(), HoldTouch::Turn),
        choice(
            key(0, 1),
            HoldView::LEGS,
            page.legs.as_str(),
            HoldTouch::Legs,
        ),
        number(key(1, 1), view.length()),
        number(key(2, 1), HoldNumber::Cleared),
        Key::words(key(0, 2), "Preview", touch(HoldTouch::Preview))
            .working(page.is_whole() && view.at != HoldAt::PresentPosition),
    ]
}

fn written(view: &HoldView, number: HoldNumber) -> String {
    let page = &view.page;
    let in_a_row = |value: u16| f64::from(value / 60 * 100 + value % 60);
    let value = match number {
        HoldNumber::Course => page.course.map(|course| course.get().round() % 360.0),
        HoldNumber::Time => Some(in_a_row(page.leg_s)),
        HoldNumber::Distance => page.leg.map(Miles::get),
        HoldNumber::Cleared => page.cleared_min.map(in_a_row),
    };
    value_of(number, value)
}

/// A value of a hold: of a time the figures in a row.
fn value_of(number: HoldNumber, value: Option<f64>) -> String {
    match number {
        HoldNumber::Course => {
            value.map_or_else(|| "___\u{b0}".to_owned(), |deg| format!("{deg:03.0}\u{b0}"))
        }
        HoldNumber::Time => sixties(value),
        HoldNumber::Distance => {
            value.map_or_else(|| "__._ NM".to_owned(), |miles| format!("{miles:.1} NM"))
        }
        HoldNumber::Cleared => format!("{} UTC", sixties(value)),
    }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, view: &HoldView) {
    canvas.rounded(PAGE, 8.0, Some(Theme::BLACK), Some((2.0, Theme::EDGE)));
    sign(canvas, SIGN);
    let title = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(TITLE, title, 200.0, view.title());
    let from = key(1, 2);
    let words = Rect::new(from.x, from.y + 12.0, KEYS.right() - from.x, from.h - 24.0);
    canvas.rounded(words, 6.0, Some(Theme::BLACK), Some((1.5, Theme::EDGE)));
    if let Some(side) = view.side() {
        let name = view.at.name();
        let told = format!("Hold {side} of {}", name.as_str());
        let style = bold(PageCaps::ROW, Theme::WHITE);
        canvas.text_fitted(words.centre(), style, words.w - 16.0, &told);
    }
}

/// The sign of a hold: a course that goes round, with its arrow.
fn sign(canvas: &mut Canvas<'_>, at: Point) {
    let [left, right] = [at.x - 11.0, at.x + 11.0];
    let [above, below] = [at.y - 5.0, at.y + 5.0];
    let way = [
        pt(right - 4.0, above),
        pt(left + 3.0, above),
        pt(left, at.y),
        pt(left + 3.0, below),
        pt(right - 3.0, below),
        pt(right, at.y),
        pt(right, above),
    ];
    canvas.path(&way, 2.0, Theme::WHITE);
}
