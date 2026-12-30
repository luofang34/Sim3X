//! The pages for an airway (sec. 4.2.2).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    AirwayChoice, AirwayKey, AirwayListView, AirwayOptionsView, AirwayRow, AirwayTouch, AirwayView,
    PlanTouch, Touch,
};

use super::entries::{row, shown};
use super::keys::{Key, Look};
use super::signs::{bare, body, waypoint};
use crate::faces::bold;

/// The options of an airway, one above the other (fig. 4-28).
const OPTIONS: Rect = Rect::new(168.0, 28.0, 212.0, 218.0);
/// The page on which one is put together: its title, three columns, and two keys under them
/// (fig. 4-25).
const TITLE: Point = pt(290.0, 18.0);
const SIGN: Point = pt(206.0, 18.0);
const COLUMNS: Rect = Rect::new(84.0, 44.0, 380.0, 72.0);
const BELOW: Rect = Rect::new(84.0, 164.0, 380.0, 72.0);
const GAP: f32 = 12.0;
/// The window with a list, its title and its rows (fig. 4-23).
const WINDOW: Rect = Rect::new(144.0, 2.0, 260.0, 248.0);
pub(super) const LIST: Rect = Rect::new(152.0, 28.0, 244.0, 216.0);
/// What stands in the place of an airway or of a point that is not chosen yet.
const EMPTY: &str = "_____";

const fn touch(touch: AirwayTouch) -> Touch {
    Touch::Plan(PlanTouch::Airway(touch))
}

fn heading(canvas: &mut Canvas<'_>, at: Point, words: &str) {
    canvas.text_fitted(at, bold(PageCaps::ROW, Theme::WHITE), 236.0, words);
}

pub(super) fn of_options(page: &AirwayOptionsView) -> Vec<Key> {
    let keys = page.keys.iter().enumerate();
    keys.map(|(nth, (key, works))| {
        let look = match key {
            AirwayKey::Collapse => Look::Switch(key.as_str().to_owned(), page.is_collapsed),
            AirwayKey::Select | AirwayKey::Remove => Look::Words(key.as_str().to_owned(), false),
        };
        let place = OPTIONS.cell([1, 3], [0, nth], 6.0);
        Key::new(place, look, touch(AirwayTouch::Option(*key))).working(*works)
    })
    .collect()
}

pub(super) fn options(canvas: &mut Canvas<'_>) {
    let at = pt(OPTIONS.centre().x, 14.0);
    heading(canvas, at, AirwayOptionsView::TITLE);
}

pub(super) fn keys(page: &AirwayView) -> Vec<Key> {
    let choice = |column, choice, value: Option<&str>| {
        let value = value.unwrap_or(EMPTY).to_owned();
        let look = Look::Value(AirwayView::words(choice).to_owned(), value);
        let place = COLUMNS.cell([3, 1], [column, 0], GAP);
        Key::new(place, look, touch(AirwayTouch::Choose(choice))).working(page.works(choice))
    };
    let below = |column, words: &str, by| {
        let place = BELOW.cell([2, 1], [column, 0], GAP);
        Key::words(place, words, touch(by)).working(page.is_whole())
    };
    let airway = page.airway.as_ref().map(|name| name.as_str());
    let exit = page.exit.as_ref().map(|ident| ident.as_str());
    vec![
        choice(1, AirwayChoice::Airway, airway),
        choice(2, AirwayChoice::Exit, exit),
        below(0, "Preview", AirwayTouch::Preview),
        below(1, "Load", AirwayTouch::Load),
    ]
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &AirwayView) {
    sign(canvas, SIGN);
    heading(canvas, TITLE, AirwayView::TITLE);
    let entry = COLUMNS.cell([3, 1], [0, 0], GAP);
    let middle = entry.centre().x;
    let label = bold(PageCaps::LABEL, Theme::WHITE);
    canvas.text_fitted(
        pt(middle, entry.y + 18.0),
        label,
        entry.w,
        AirwayView::ENTRY,
    );
    let value = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(
        pt(middle, entry.y + 48.0),
        value,
        entry.w,
        page.entry.as_str(),
    );
}

/// The sign of an airway: a way over points.
fn sign(canvas: &mut Canvas<'_>, at: Point) {
    let points = [
        pt(at.x - 18.0, at.y + 6.0),
        pt(at.x - 6.0, at.y - 3.0),
        pt(at.x + 8.0, at.y),
        pt(at.x + 18.0, at.y - 7.0),
    ];
    canvas.path(&points, 1.5, Theme::WHITE);
    for point in points {
        canvas.disc(point, 2.5, Theme::FOCUS);
    }
}

fn line(nth: usize) -> Rect {
    row(LIST, 3, nth)
}

pub(super) fn of_list(page: &AirwayListView) -> Vec<Key> {
    let key = |(nth, shown)| match shown {
        AirwayRow::Airway(name) => {
            Key::words(line(nth), name.as_str(), touch(AirwayTouch::Row(nth)))
        }
        AirwayRow::Exit(_) => bare(line(nth), PlanTouch::Airway(AirwayTouch::Row(nth))),
    };
    shown(&page.lines).map(key).collect()
}

pub(super) fn list(canvas: &mut Canvas<'_>, page: &AirwayListView) {
    canvas.rounded(WINDOW, 8.0, Some(Theme::BLACK), Some((2.0, Theme::EDGE)));
    let title = page.of.map_or_else(
        || page.title().to_owned(),
        |airway| format!("{} - {}", page.title(), airway.as_str()),
    );
    heading(canvas, pt(WINDOW.centre().x, 14.0), &title);
    for (nth, shown) in shown(&page.lines) {
        let AirwayRow::Exit(place) = shown else {
            continue;
        };
        let key = line(nth);
        body(canvas, key);
        // The figure has the region under a point without a name.
        let below = if place.name.is_empty() {
            place.region
        } else {
            place.name
        };
        let words = [place.waypoint.ident.as_str(), below.as_str()];
        waypoint(
            canvas,
            key,
            words,
            Some(place.waypoint.kind),
            [Theme::WHITE; 2],
        );
    }
}
