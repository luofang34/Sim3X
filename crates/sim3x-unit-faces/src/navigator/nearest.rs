//! The pages with what is nearest to the aircraft (sec. 12).

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{
    Listed, NearestStations, NearestTouch, NearestView, NearestWaypoints, PlaceLine, Touch,
};

use super::airspace;
use super::entries::{self, ROWS, TITLE, WAY, frame, leads, row, shown, way};
use super::keys::{Key, Look};
use super::measured::measured;
use super::settings::{tiles, title};
use super::signs::{body, waypoint};
use super::writing::Writing;
use crate::faces::bold;

/// How wide the part of a row with a frequency or a runway is.
const TOLD: f32 = 112.0;

const fn touch(touch: NearestTouch) -> Touch {
    Touch::Nearest(touch)
}

/// The parts of a row: what it is, the way there, and what else is told.
fn columns(count: usize, nth: usize) -> [Rect; 3] {
    let inside = row(ROWS, count, nth).inset(3.0);
    let (named, rest) = inside.split_left(inside.w - WAY - TOLD);
    let (way, told) = rest.split_left(WAY);
    [named, way, told]
}

pub(super) fn keys(page: &NearestView, writing: &Writing) -> Vec<Key> {
    match page {
        NearestView::Menu(rows) => {
            tiles(rows, |key| (key.as_str(), touch(NearestTouch::Menu(key))))
        }
        NearestView::Waypoints(page) => of_waypoints(page, writing),
        NearestView::Airspaces(page) => airspace::of_list(page),
        NearestView::Stations(page) => {
            let lines = shown(&page.lines).map(|(nth, line)| {
                let [_, _, key] = columns(page.lines.len(), nth);
                Key::words(
                    key,
                    leads(&line, writing),
                    touch(NearestTouch::Frequency(nth)),
                )
            });
            lines.collect()
        }
    }
}

fn of_waypoints(page: &NearestWaypoints, writing: &Writing) -> Vec<Key> {
    let mut keys = Vec::new();
    for (nth, line) in shown(&page.lines) {
        let [named, _, told] = columns(page.lines.len(), nth);
        keys.push(Key::new(
            named,
            Look::Bare,
            touch(NearestTouch::Waypoint(nth)),
        ));
        if let Listed::Sends(frequency, heard) = line.place.listed {
            let mut words = writing.frequency(frequency);
            if !heard.is_empty() {
                words = format!("{words}\n{}", heard.as_str());
            }
            keys.push(Key::words(told, words, touch(NearestTouch::Frequency(nth))));
        }
    }
    keys
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &NearestView, writing: &Writing) {
    match page {
        NearestView::Menu(_) => title(canvas, NearestView::MENU),
        NearestView::Waypoints(page) => waypoints(canvas, page, writing),
        NearestView::Airspaces(page) => airspace::list(canvas, page),
        NearestView::Stations(page) => stations(canvas, page, writing),
    }
}

/// The title of a list, and what its columns have.
fn heads(canvas: &mut Canvas<'_>, words: &str, told: &str) {
    let [named, way, last] = columns(1, 0);
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    canvas.text_fitted(TITLE, style, named.right() - TITLE.x, words);
    let small = bold(PageCaps::SMALL, Theme::LABEL);
    for (column, words) in [(way, NearestView::WAY), (last, told)] {
        let at = pt(column.centre().x, TITLE.y);
        canvas.text_fitted(at, small, column.w - 6.0, words);
    }
}

fn waypoints(canvas: &mut Canvas<'_>, page: &NearestWaypoints, writing: &Writing) {
    heads(canvas, page.title(), page.told());
    for (nth, line) in shown(&page.lines) {
        let count = page.lines.len();
        frame(canvas, row(ROWS, count, nth));
        let [named, there, told] = columns(count, nth);
        let place = &line.place;
        body(canvas, named);
        let words = [place.waypoint.ident.as_str(), line.name()];
        let colours = [Theme::WHITE; 2];
        waypoint(canvas, named, words, Some(place.waypoint.kind), colours);
        let to = (place.distance, line.bearing, place.ahead);
        way(canvas, there, to, writing);
        besides(canvas, told, &line, writing);
    }
}

/// What is told in `place` and is no key.
fn besides(canvas: &mut Canvas<'_>, place: Rect, line: &PlaceLine, writing: &Writing) {
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let room = place.w - 16.0;
    match line.place.listed {
        Listed::Nothing | Listed::Sends(..) => {}
        Listed::Beacon(khz) => {
            canvas.text_fitted(place.centre(), style, room, &format!("{khz}.0"));
        }
        Listed::Landing {
            approach,
            runway_ft,
        } => {
            let right = place.right() - 8.0;
            let long = runway_ft.map_or_else(String::new, |feet| writing.height(feet));
            for (down, words) in [(20.0, approach.as_str()), (49.0, long.as_str())] {
                measured(
                    canvas,
                    pt(right, place.y + down),
                    style.right(),
                    room,
                    words,
                );
            }
        }
    }
}

fn stations(canvas: &mut Canvas<'_>, page: &NearestStations, writing: &Writing) {
    heads(canvas, page.title(), NearestView::FREQUENCY);
    for (nth, line) in shown(&page.lines) {
        let count = page.lines.len();
        frame(canvas, row(ROWS, count, nth));
        let [named, there, _] = columns(count, nth);
        let entry = &line.entry;
        let words = match entry.name.as_str() {
            "" => entry.station.as_str(),
            name => name,
        };
        let style = bold(PageCaps::ROW, Theme::WHITE).left();
        let at = pt(named.x + 10.0, named.y + 20.0);
        canvas.text_fitted(at, style, named.w - 16.0, words);
        let ends = [there.y + 2.0, there.bottom() - 2.0].map(|y| pt(there.x, y));
        canvas.path(&ends, entries::EDGE, Theme::RULE);
        let to = (Some(entry.distance), line.bearing, entry.ahead);
        way(canvas, there, to, writing);
    }
}
