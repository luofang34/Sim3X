//! The pages that find a waypoint without its identifier (sec. 4.1).

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{PlanTouch, SoughtList, SoughtView, Touch, WaypointSource};

use super::entries::{EDGE, ROWS, WAY, row, shown, title, way};
use super::keys::Key;
use super::pads;
use super::signs::{bare, body, waypoint};
use super::writing::Writing;
use crate::faces::bold;

/// The keys with the sources (fig. 4-6).
const SOURCES: Rect = Rect::new(75.0, 62.0, 388.0, 146.0);
const GAP: f32 = 10.0;

pub(super) fn keys(page: &SoughtView) -> Vec<Key> {
    match page {
        SoughtView::Menu => WaypointSource::ALL.iter().enumerate().map(source).collect(),
        SoughtView::Words(page) => pads::of_words(&page.keys),
        SoughtView::List(page) => {
            let lines = shown(&page.lines);
            let key = |(nth, _)| bare(line(nth), PlanTouch::Found(nth));
            lines.map(key).collect()
        }
    }
}

fn source((nth, source): (usize, &WaypointSource)) -> Key {
    let place = SOURCES.cell([3, 2], [nth % 3, nth / 3], GAP);
    let touch = Touch::Plan(PlanTouch::FindIn(*source));
    Key::words(place, source.as_str(), touch)
}

fn line(nth: usize) -> Rect {
    row(ROWS, 3, nth)
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &SoughtView, writing: &Writing) {
    match page {
        SoughtView::Menu => super::plan::heading(canvas, SoughtView::MENU),
        SoughtView::Words(page) => {
            pads::words(canvas, page.label(), &page.entry, &page.keys);
        }
        SoughtView::List(page) => list(canvas, page, writing),
    }
}

fn list(canvas: &mut Canvas<'_>, page: &SoughtList, writing: &Writing) {
    title(canvas, page.title());
    if page.is_empty {
        let style = bold(PageCaps::ROW, Theme::WHITE);
        canvas.text_fitted(ROWS.centre(), style, ROWS.w, SoughtList::NONE);
    }
    for (nth, found) in shown(&page.lines) {
        let key = line(nth);
        body(canvas, key);
        let (named, there) = key.split_left(key.w - WAY);
        let place = &found.place;
        let words = [place.waypoint.ident.as_str(), place.name.as_str()];
        let kind = Some(place.waypoint.kind);
        waypoint(canvas, named, words, kind, [Theme::WHITE; 2]);
        let ends = [there.y + 5.0, there.bottom() - 5.0].map(|y| pt(there.x, y));
        canvas.path(&ends, EDGE, Theme::RULE);
        let to = (place.distance, found.bearing, place.ahead);
        way(canvas, there, to, writing);
    }
}
