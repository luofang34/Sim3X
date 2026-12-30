//! The page for a direct course (sec. 5.1 to 5.4).

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{
    DirectLine, DirectList, DirectTab, DirectTouch, DirectView, NearestLine, PlanNumber, PlanTouch,
    RowKind, Touch,
};

use super::entries::{needle, shown};
use super::keys::{Key, Look};
use super::measured::measured;
use super::signs::{bare, body, direct, waypoint};
use super::writing::{Writing, angle};
use crate::faces::bold;

/// Where the sign of the page stands, over the tabs.
const SIGN: Point = pt(106.0, 18.0);
/// The tabs, one under the other.
const TABS: Rect = Rect::new(76.0, 34.0, 106.0, 214.0);
/// The frame round what belongs to the tab that is chosen, which grows out of that tab.
const FRAME: Rect = Rect::new(180.0, 4.0, 296.0, 244.0);
pub(super) const EDGE: f32 = 5.0;
/// The ground of the tab that is chosen, and that of the others.
const CHOSEN: Rgba8 = Rgba8::rgb(224, 242, 251);
pub(super) const OTHER: Rgba8 = Rgba8::rgb(143, 166, 210);
const GAP: f32 = 4.0;
/// How wide the keys beside the waypoint are.
const KEYS: f32 = 98.0;
/// Under the waypoint: the state it is in, and the way there.
const REGION: f32 = 104.0;
const BEARING: f32 = 178.0;
const DISTANCE: f32 = 216.0;

/// Where the rows of a list stand, or what else belongs to that tab.
pub(super) fn inside() -> Rect {
    FRAME.inset(EDGE + 3.0)
}

fn line(nth: usize) -> Rect {
    inside().cell([1, 3], [0, nth], GAP)
}

/// The waypoint, and the keys at its right.
fn parts() -> [Rect; 3] {
    let Rect { x, y, w, .. } = inside();
    let Rect { h, .. } = line(0);
    let key = |nth| Rect {
        x: x + w - KEYS,
        w: KEYS,
        ..line(nth)
    };
    [Rect::new(x, y, w - KEYS - GAP, h), key(0), key(1)]
}

fn touch(touch: DirectTouch) -> Touch {
    Touch::Plan(PlanTouch::Direct(touch))
}

fn tabs() -> impl Iterator<Item = (Rect, DirectTab)> {
    let tabs = DirectTab::ALL.iter().enumerate();
    tabs.map(|(nth, tab)| (TABS.cell([1, 3], [0, nth], 8.0), *tab))
}

pub(super) fn keys(page: &DirectView) -> Vec<Key> {
    let tabs = tabs().map(|(place, tab)| bare(place, PlanTouch::Direct(DirectTouch::Tab(tab))));
    let mut keys: Vec<Key> = tabs.collect();
    let choice = |nth| bare(line(nth), PlanTouch::Direct(DirectTouch::Line(nth)));
    match page {
        DirectView::Waypoint {
            chosen,
            course,
            hold: loaded,
            ..
        } => {
            let [place, course_to, hold] = parts();
            keys.push(if chosen.is_some() {
                bare(place, PlanTouch::Direct(DirectTouch::Waypoint))
            } else {
                Key::words(place, DirectView::EMPTY, touch(DirectTouch::Waypoint))
            });
            let value = |name: &str, value| Look::Value(name.to_owned(), value);
            let to = Key::new(
                course_to,
                value(PlanNumber::Course.as_str(), angle(*course)),
                touch(DirectTouch::Course),
            );
            keys.push(to.working(chosen.is_some() && course.is_some()));
            let hold = Key::new(
                hold,
                value("Hold", angle(*loaded)),
                touch(DirectTouch::Hold),
            );
            keys.push(hold.working(chosen.is_some()));
        }
        DirectView::List(DirectList::Plan(lines)) => {
            let lines = shown(lines);
            keys.extend(lines.map(|(nth, line)| choice(nth).working(line.works)));
        }
        DirectView::List(DirectList::Nearest(places)) => {
            keys.extend(shown(places).map(|(nth, _)| choice(nth)));
        }
    }
    keys
}

/// The frame round what belongs to a tab.
pub(super) fn tab_frame(canvas: &mut Canvas<'_>, frame: Rect) {
    canvas.rounded(frame, 8.0, Some(Theme::BLACK), Some((EDGE, CHOSEN)));
}

/// The tab that is chosen. No gap lies between it and the `frame` that grows out of it.
pub(super) fn chosen_tab(canvas: &mut Canvas<'_>, place: Rect, frame: Rect) {
    canvas.rounded(place, 6.0, Some(CHOSEN), None);
    let middle = place.centre().x;
    let [from, to] = if middle < frame.x {
        [middle, frame.x + EDGE / 2.0]
    } else {
        [frame.right() - EDGE / 2.0, middle]
    };
    canvas.fill(Rect::new(from, place.y, to - from, place.h), CHOSEN);
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &DirectView, writing: &Writing) {
    tab_frame(canvas, FRAME);
    for (place, tab) in tabs() {
        if tab == page.tab() {
            chosen_tab(canvas, place, FRAME);
        } else {
            canvas.rounded(place, 6.0, Some(OTHER), None);
        }
        let style = bold(PageCaps::LABEL, Theme::BLACK);
        canvas.text_fitted(place.centre(), style, place.w - 10.0, tab.as_str());
    }
    direct(canvas, SIGN, Theme::WHITE);
    match page {
        DirectView::Waypoint { chosen, place, .. } => {
            if let Some(chosen) = chosen {
                let [key, ..] = parts();
                body(canvas, key);
                let name = place.map(|place| place.name);
                let name = name.as_ref().map_or("", |name| name.as_str());
                let words = [chosen.ident.as_str(), name];
                let colours = [Theme::CYAN, Theme::WHITE];
                waypoint(canvas, key, words, Some(chosen.kind), colours);
            }
            way(canvas, page, writing);
        }
        DirectView::List(DirectList::Plan(lines)) => {
            for (nth, shown) in shown(lines) {
                of_plan(canvas, line(nth), &shown);
            }
        }
        DirectView::List(DirectList::Nearest(places)) => {
            for (nth, shown) in shown(places) {
                nearest(canvas, line(nth), &shown, writing);
            }
        }
    }
}

/// Where the waypoint lies: dashes until one was chosen.
fn way(canvas: &mut Canvas<'_>, page: &DirectView, writing: &Writing) {
    let DirectView::Waypoint { place, bearing, .. } = page else {
        return;
    };
    let [key, ..] = parts();
    let (left, right) = (key.x + 6.0, key.right() - 6.0);
    let value = bold(PageCaps::TITLE, Theme::WHITE);
    if let Some(place) = place {
        let at = pt(left, REGION);
        canvas.text_fitted(at, value.left(), key.w - 12.0, place.region.as_str());
    }
    let label = bold(PageCaps::LABEL, Theme::WHITE).left();
    let distance = place.and_then(|place| place.distance);
    for (y, name, written) in [
        (BEARING, "BRG:", angle(*bearing)),
        (DISTANCE, "DIS:", writing.distance_or_dashes(distance)),
    ] {
        canvas.text(pt(left, y), label, name);
        measured(canvas, pt(right, y), value.right(), 100.0, &written);
    }
    if let Some(ahead) = place.and_then(|place| place.ahead) {
        needle(canvas, pt(left + 66.0, BEARING), ahead.get() as f32);
    }
}

/// A point of the plan that can be chosen.
pub(super) fn of_plan(canvas: &mut Canvas<'_>, key: Rect, shown: &DirectLine) {
    body(canvas, key);
    let kind = match shown.kind {
        RowKind::Waypoint(kind) => Some(kind),
        RowKind::AlongTrack
        | RowKind::Hold
        | RowKind::Leg
        | RowKind::Airway { .. }
        | RowKind::Procedure(_) => None,
    };
    let ink = if shown.works {
        Theme::WHITE
    } else {
        Theme::DISABLED
    };
    let words = [shown.ident.as_str(), shown.name.as_str()];
    waypoint(canvas, key, words, kind, [ink; 2]);
}

/// An airport and the way to it.
fn nearest(canvas: &mut Canvas<'_>, key: Rect, shown: &NearestLine, writing: &Writing) {
    body(canvas, key);
    let words = [shown.ident.as_str(), shown.name.as_str()];
    waypoint(canvas, key, words, None, [Theme::WHITE; 2]);
    let y = key.y + key.h * 0.32;
    let style = bold(PageCaps::ROW, Theme::WHITE).right();
    let far = writing.distance_or_dashes(shown.distance);
    measured(canvas, pt(key.right() - 10.0, y), style, 90.0, &far);
    if let Some(ahead) = shown.ahead {
        needle(canvas, pt(key.right() - 118.0, y), ahead.get() as f32);
    }
}
