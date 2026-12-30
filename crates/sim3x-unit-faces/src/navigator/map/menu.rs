//! The menu of the map, and what it lets lie over the ground (sec. 8.1 and 8.1.1; fig. 8-3).

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{MapOverlay, MapSetup, MapTouch, OverlaysView, Touch};

use super::super::entries::{EDGE, frame};
use super::super::keys::{Key, Look};
use super::super::settings::title;
use crate::faces::bold;

/// Where the title stands: at the right of the page the slider begins.
const TITLE: Point = pt(223.0, 30.0);
/// The keys to the other pages, and those for the corners in the frame that they share.
const UPPER: Rect = Rect::new(89.0, 76.0, 269.0, 66.0);
const FRAME: Rect = Rect::new(83.0, 160.0, 281.0, 86.0);
const LOWER: Rect = Rect::new(89.0, 173.0, 269.0, 66.0);
const GAP: f32 = 10.0;

/// The column of the slider, the tab with its name and the bar in it.
const COLUMN: Rect = Rect::new(385.0, 4.0, 78.0, 244.0);
const NAME: Rect = Rect::new(318.0, 4.0, 72.0, 60.0);
const BAR: Rect = Rect::new(393.5, 24.0, 61.0, 193.0);
/// Where the words at the ends of the bar stand.
const MOST: f32 = 14.0;
const LEAST: f32 = 233.0;
/// Where the handle stands when nothing is left out, and how far it goes for each step.
const FIRST: f32 = 34.0;
const STEP: f32 = 60.0;
const HANDLE: [f32; 2] = [80.0, 17.0];
/// The colours of the bar from its top to its foot, of the lines on it and of the handle.
const LIGHT: Rgba8 = Rgba8::rgb(116, 212, 236);
const DARK: Rgba8 = Rgba8::rgb(52, 92, 176);
const LINE: Rgba8 = Rgba8::rgb(178, 222, 240);
const GRIP: Rgba8 = Rgba8::rgb(24, 172, 178);
const NOTCH: Rgba8 = Rgba8::rgb(8, 84, 92);

/// The keys of the page 'Map Overlays'. How many stand in a row is assumed: the figures show the
/// keys, and none the page.
const OVERLAYS: Rect = Rect::new(84.0, 40.0, 380.0, 202.0);

pub(super) fn of_menu() -> Vec<Key> {
    let pairs = [
        (UPPER, 0, "Map\nOverlays", MapTouch::Overlays),
        (UPPER, 1, "Map Setup", MapTouch::Setup),
        (LOWER, 0, "Change\nUser Fields", MapTouch::Configure),
        (LOWER, 1, "Restore\nDefaults", MapTouch::UsualCorners),
    ];
    let words = pairs.map(|(row, nth, words, touch)| {
        Key::words(row.cell([2, 1], [nth, 0], GAP), words, Touch::Map(touch))
    });
    let steps = (0..=MapSetup::LEAST).map(|step| {
        let room = Rect::centred(place(step), COLUMN.w, STEP);
        Key::new(room, Look::Bare, Touch::Map(MapTouch::LeaveOut(step)))
    });
    words.into_iter().chain(steps).collect()
}

/// Where the handle stands while so much is left out.
fn place(step: u8) -> Point {
    pt(COLUMN.centre().x, FIRST + STEP * f32::from(step))
}

/// How much the crew leaves out with a finger that came down at `start` and is at `at` now: none
/// for one that did not come down on the slider. The finger may leave it at the side.
pub(super) fn left_out(start: Point, at: Point) -> Option<u8> {
    let step = ((at.y - FIRST) / STEP).round();
    let step = step.clamp(0.0, f32::from(MapSetup::LEAST));
    COLUMN.contains(start).then_some(step as u8)
}

pub(super) fn menu(canvas: &mut Canvas<'_>, left_out: u8) {
    canvas.text(TITLE, bold(PageCaps::TITLE, Theme::WHITE), "Map Menu");
    canvas.rounded(FRAME, 8.0, None, Some((EDGE, Theme::EDGE_WITHIN)));
    let name = bold(PageCaps::LABEL, Theme::WHITE);
    let words = "Map User Fields";
    let at = pt(FRAME.centre().x, FRAME.y);
    let wide = canvas.width(name, words) + 12.0;
    canvas.fill(Rect::centred(at, wide, 4.0), Theme::BLACK);
    canvas.text(at, name, words);
    detail(canvas, left_out);
}

/// The slider with which the crew leaves out what crowds the map.
fn detail(canvas: &mut Canvas<'_>, left_out: u8) {
    for part in [NAME, COLUMN] {
        frame(canvas, part);
    }
    // No edge lies between the name and the slider.
    let joint = Rect::new(
        COLUMN.x - 1.0,
        NAME.y + 2.0,
        NAME.right() - COLUMN.x,
        NAME.h - 4.0,
    );
    canvas.fill(joint, Theme::BLACK);
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    for (nth, word) in ["Map", "Detail"].into_iter().enumerate() {
        let at = NAME.cell([1, 3], [0, nth], 0.0).centre();
        canvas.text(pt(at.x - 2.0, at.y + 6.0), style, word);
    }
    let x = COLUMN.centre().x;
    canvas.text(pt(x, MOST), style, "Most");
    canvas.text(pt(x, LEAST), style, "Least");
    canvas.shade(BAR, LIGHT, DARK);
    for step in 0..=MapSetup::LEAST {
        let Point { y, .. } = place(step);
        canvas.fill(Rect::new(BAR.x, y - 1.0, BAR.w, 2.0), LINE);
    }
    let [wide, tall] = HANDLE;
    let handle = Rect::centred(place(left_out), wide, tall);
    canvas.rounded(handle, 4.0, Some(GRIP), Some((EDGE, NOTCH)));
    for nth in 0..5 {
        let notch = handle.inset(8.0).cell([5, 1], [nth, 0], 0.0).centre();
        canvas.fill(Rect::centred(notch, 1.6, 7.0), NOTCH);
    }
}

pub(super) fn of_overlays(page: &OverlaysView) -> Vec<Key> {
    let overlays = MapOverlay::ALL.iter().enumerate().map(|(nth, overlay)| {
        let place = OVERLAYS.cell([3, 3], [nth % 3, nth / 3], 8.0);
        let name = overlay.as_str().to_owned();
        let look = match overlay {
            MapOverlay::Topography => Look::Switch(name, page.topography),
            MapOverlay::Airways => Look::Value(name, page.airways.as_str().to_owned()),
            MapOverlay::Terrain => Look::Switch(name, page.terrain),
            MapOverlay::Rain => Look::Switch(name, page.rain),
            MapOverlay::Traffic => Look::Switch(name, page.traffic),
        };
        Key::new(place, look, Touch::Map(MapTouch::Overlay(*overlay)))
    });
    overlays.collect()
}

pub(super) fn overlays(canvas: &mut Canvas<'_>) {
    title(canvas, "Map Overlays");
}
