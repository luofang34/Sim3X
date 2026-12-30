//! The map while the crew changes the plan on it: that plan in a bar at the top, the keys that lie
//! over the map, and what follows the finger (sec. 8.3.3; fig. 8-43 to 8-46).

use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_chart::symbols;
use sim3x_navigator::{EditTouch, EditView, MapPageView, MapTouch, MapView, NAMED, Offered, Touch};

use super::super::keys::{Key, Look, Sign};
use super::super::signs;
use super::pan::{disc, movable, spot};
use super::{MAP, OnMap, projection};
use crate::faces::bold;

/// The bar at the top, how round its corners are, and its edge.
pub(super) const BAR: Rect = Rect::new(70.0, 2.5, 408.0, 42.5);
const CORNER: f32 = 6.0;
const EDGE: (f32, Rgba8) = (1.5, Rgba8::rgb(110, 114, 118));
/// Where its words begin, and how far from its top their two lines stand.
const WORDS: f32 = 110.0;
const LINES: [f32; 2] = [13.5, 33.0];
/// How wide an arrow between two names is, with the room round it, and what stands for the names
/// that are left out.
const ARROW: f32 = 28.0;
const MORE: &str = "...";

/// The sign at its left: a course through three points, with the aircraft on it.
const COURSE: [Point; 3] = [pt(75.5, 34.0), pt(94.5, 23.5), pt(104.0, 34.5)];
const AIRCRAFT: (Point, f32, f32) = (pt(84.0, 22.8), 10.0, 1.15);
const DOT: f32 = 2.2;

/// The two keys at the foot of the map.
const UNDO: Rect = Rect::new(71.0, 183.0, 66.0, 64.0);
pub(super) const DONE: Rect = Rect::new(401.0, 183.0, 76.0, 64.0);

/// How large a key for one of several waypoints is, how far from the place of these it stands to
/// each side, and how far such keys stand from the edges of the map.
const OFFER: [f32; 2] = [105.0, 64.0];
const BESIDE: f32 = 34.0;
const GAP: f32 = 3.0;

/// How wide the line to the finger is.
const PULLED: f32 = 3.6;

/// The plan that is changed on `page`, with the map that is there for it.
fn edited(page: &MapPageView) -> Option<(&EditView, MapProjection)> {
    let looks = page.looks.as_ref()?;
    Some((page.edit.as_ref()?, projection(looks, page.range)))
}

fn touch(touch: EditTouch) -> Touch {
    Touch::Map(MapTouch::Edit(touch))
}

/// The keys that lie over the map meanwhile.
pub(super) fn keys(page: &MapPageView) -> Vec<Key> {
    let Some((edit, map)) = edited(page) else {
        return Vec::new();
    };
    let undo = Look::Signed(Sign::Undo, EditView::UNDO);
    let undo = Key::new(UNDO, undo, touch(EditTouch::Undo));
    let done = Key::words(DONE, EditView::DONE, touch(EditTouch::Done)).sized(PageCaps::TITLE);
    let undo = Some(undo).filter(|_| edit.has_way_back);
    let done = Some(done).filter(|_| edit.is_changed);
    let offered = edit
        .offered
        .iter()
        .flat_map(|offered| offers(offered, &map));
    undo.into_iter().chain(done).chain(offered).collect()
}

/// A key for each of several waypoints, in pairs beside their place, as far from the edges of the
/// map as it has to be to be read whole.
fn offers(offered: &Offered, map: &MapProjection) -> Vec<Key> {
    let waypoints: Vec<_> = offered.waypoints.iter().flatten().collect();
    let [wide, high] = OFFER;
    let at = map.project(offered.at.latitude.get(), offered.at.longitude.get());
    let free = Rect::new(MAP.x, BAR.bottom(), MAP.w, MAP.bottom() - BAR.bottom()).inset(GAP);
    let half = BESIDE + wide;
    let x = at.x.min(free.right() - half).max(free.x + half);
    let row = high + GAP;
    let all = row * waypoints.len().div_ceil(2) as f32 - GAP;
    let top = (at.y - all / 2.0).min(free.bottom() - all).max(free.y);
    let keys = waypoints.into_iter().enumerate().map(|(nth, waypoint)| {
        let left = if nth % 2 == 0 { x - half } else { x + BESIDE };
        let place = Rect::new(left, top + row * (nth / 2) as f32, wide, high);
        Key::new(place, Look::Ident(*waypoint), touch(EditTouch::Choose(nth)))
            .sized(PageCaps::LABEL)
    });
    keys.collect()
}

/// Whether nothing of that lies over the map at `at`.
pub(super) fn is_free(page: &MapPageView, at: Point) -> bool {
    let is_there = |key: &Key| key.rect.contains(at);
    page.edit.is_none() || !(BAR.contains(at) || keys(page).iter().any(is_there))
}

/// Draws the bar with the names of the changed plan.
pub(super) fn draw(canvas: &mut Canvas<'_>, edit: &EditView) {
    canvas.rounded(BAR, CORNER, Some(Theme::BLACK), Some(EDGE));
    sign(canvas);
    let [title, names] = LINES.map(|down| BAR.y + down);
    let style = bold(PageCaps::LABEL, Theme::WHITE).left();
    canvas.text(pt(WORDS, title), style, EditView::TITLE);
    let mut words: Vec<&str> = edit
        .names
        .iter()
        .flatten()
        .map(|name| name.as_str())
        .collect();
    if edit.has_more {
        words.insert(words.len().min(1), MORE);
    }
    // As many of the longest names would not go beside each other in letters of that size.
    let arrows = ARROW * NAMED as f32;
    let room = BAR.right() - WORDS - 6.0 - arrows - canvas.width(style, MORE);
    let mut x = WORDS;
    for (nth, word) in words.iter().enumerate() {
        if nth > 0 {
            signs::arrow(canvas, pt(x + ARROW / 2.0, names), style.colour);
            x += ARROW;
        }
        let most = room / NAMED as f32;
        canvas.text_fitted(pt(x, names), style, most, word);
        x += canvas.width(style, word).min(most);
    }
}

/// A course through three points with the aircraft on it.
fn sign(canvas: &mut Canvas<'_>) {
    let [from, over, to] = COURSE;
    canvas.path(&[from, over], 1.6, Theme::MAGENTA);
    canvas.path(&[over, to], 1.6, Theme::WHITE);
    for (at, colour) in [
        (from, Theme::MAGENTA),
        (over, Theme::FOCUS),
        (to, Theme::FOCUS),
    ] {
        canvas.disc(at, DOT, colour);
    }
    let (at, size, clockwise_rad) = AIRCRAFT;
    symbols::ownship(canvas, at, clockwise_rad, size);
}

/// Draws what lies under the waypoints of which the crew has to choose one.
pub(super) fn beneath(canvas: &mut Canvas<'_>, edit: &EditView, map: &MapProjection) {
    let waypoints = edit.offered.iter().flat_map(|offered| offered.waypoints);
    for waypoint in waypoints.flatten() {
        disc(canvas, &waypoint, map);
    }
}

/// Draws the lines from what the finger has pulled away to the finger, over the plan as it still
/// is.
pub(super) fn pulled(
    canvas: &mut Canvas<'_>,
    edit: &EditView,
    map: &MapProjection,
    on_map: &OnMap<'_>,
) {
    let Some(to) = &edit.pulled else {
        return;
    };
    let finger = map.project(to.latitude.get(), to.longitude.get());
    for end in on_map.pulled.into_iter().flatten() {
        let end = map.project(end.lat_deg, end.lon_deg);
        symbols::line(canvas, [end, finger], PULLED, Theme::CYAN);
    }
}

/// What a finger does that comes down at `at` on the free map while the plan is changed.
pub(in crate::navigator) fn held(page: &MapView, at: Point) -> Option<Touch> {
    let (page, map) = movable(page)?;
    page.edit?;
    Some(touch(EditTouch::Hold(spot(&map, at)?)))
}

/// What it does as it is lifted, or goes away.
pub(in crate::navigator) fn lifted(page: &MapView, how: EditTouch) -> Option<Touch> {
    let (page, _) = movable(page)?;
    page.edit.map(|_| touch(how))
}
