//! What stands round the edge of the map: the arrow to the north, the scale, and in each corner a
//! value that the crew chooses (sec. 8.1.3; fig. 8-1 and 8-35).

use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{Field, FieldData, FieldView, MapPageView, MapTouch, Touch};

use super::super::keys::{Key, Look};
use super::super::measured::{measured, rimmed};
use super::super::signs::body;
use super::super::writing::{Writing, in_lines};
use super::{LENGTH, MAP, edit, pan};
use crate::faces::bold;

/// Where the scale begins, and its foot: on the map, in its corner while it is moved or the plan is
/// changed on it, and beside the key that stands there once something is (fig. 8-38, 8-43 and 8-44).
const SCALE: Point = pt(308.5, 244.0);
const SCALE_ASIDE: [Point; 2] = [pt(419.0, 244.0), pt(347.0, 244.0)];
/// How tall its ends are.
const END: f32 = 7.0;
/// Where the arrow to the north stands, and the words under it: on the map, and beside the keys
/// that lie over it while it is moved (fig. 8-50).
const ARROW: [Point; 2] = [pt(112.7, 102.0), pt(111.4, 138.5)];
const ARROW_MOVED: [Point; 2] = [pt(229.0, 36.5), pt(229.0, 75.5)];
/// The corners, row by row, and how far under the top of each the name of its value stands and
/// the value.
const CORNERS: [Rect; 4] = [
    Rect::new(68.0, 1.0, 112.0, 65.0),
    Rect::new(368.0, 1.0, 112.0, 65.0),
    Rect::new(68.0, 185.0, 112.0, 65.0),
    Rect::new(368.0, 185.0, 112.0, 65.0),
];
const NAME: f32 = 14.0;
const VALUE: f32 = 42.0;

/// The keys of the corners: each while the crew chooses what stands in them, and otherwise one
/// that holds a key itself.
pub(super) fn keys(page: &MapPageView, are_chosen: bool) -> Vec<Key> {
    let corners = CORNERS.into_iter().zip(&page.corners).enumerate();
    let keys = corners.filter_map(|(nth, (place, shown))| {
        let look = match shown {
            _ if are_chosen => Look::Bare,
            Some(shown) if !has_value(shown) => Look::Words(in_lines(shown.field.as_str()), false),
            _ => return None,
        };
        Some(Key::new(place, look, Touch::Map(MapTouch::Corner(nth))))
    });
    keys.collect()
}

pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    page: &MapPageView,
    map: &MapProjection,
    writing: &Writing,
) {
    let [at, under] = arrow_at(page);
    arrow(canvas, at, map.screen_angle(0.0));
    let words = bold(PageCaps::SMALL, Theme::WHITE);
    rimmed(canvas, under, words, page.up.as_str());
    scale(canvas, page);
    for (place, shown) in CORNERS.into_iter().zip(&page.corners) {
        let Some(shown) = shown.as_ref().filter(|shown| has_value(shown)) else {
            continue;
        };
        let x = place.centre().x;
        rimmed(canvas, pt(x, place.y + NAME), words, shown.field.as_str());
        let value = bold(PageCaps::DIALLED, Theme::WHITE);
        let at = pt(x, place.y + VALUE);
        rimmed(canvas, at, value, &writing.field(shown));
    }
}

/// Where the arrow stands on the `page`, and the words under it.
const fn arrow_at(page: &MapPageView) -> [Point; 2] {
    if page.pan.is_some() {
        ARROW_MOVED
    } else {
        ARROW
    }
}

/// Where that stands, so that the names on the map which have a choice find another place.
pub(super) fn taken(page: &MapPageView) -> impl Iterator<Item = Rect> {
    let ([arrow, words], foot) = (arrow_at(page), foot(page));
    let [wide, high] = [LENGTH + 8.0, if page.is_auto { 40.0 } else { 23.0 }];
    let fixed = [
        Rect::centred(arrow, 46.0, 46.0),
        Rect::centred(words, 60.0, 14.0),
        Rect::new(foot.x - 4.0, foot.y + 2.0 - high, wide, high),
    ];
    let corners = CORNERS.into_iter().zip(&page.corners);
    let corners = corners.filter_map(|(place, shown)| shown.is_some().then_some(place));
    let column = page.pan.is_some().then_some(pan::COLUMN);
    let keys = edit::keys(page).into_iter().map(|key| key.rect);
    let bar = page.edit.is_some().then_some(edit::BAR);
    let beneath = column.into_iter().chain(bar).chain(keys);
    fixed.into_iter().chain(corners).chain(beneath)
}

/// The same while the crew chooses what stands in the corners: over a darker map, each on a key.
pub(super) fn chosen(canvas: &mut Canvas<'_>, page: &MapPageView, writing: &Writing) {
    canvas.fill(MAP, Theme::SHADE);
    let words = bold(PageCaps::TITLE, Theme::WHITE);
    rimmed(canvas, MAP.centre(), words, MapPageView::CONFIGURE);
    for (place, shown) in CORNERS.into_iter().zip(&page.corners) {
        body(canvas, place);
        let room = place.w - 12.0;
        if let Some(shown) = shown.as_ref().filter(|shown| has_value(shown)) {
            let [name_at, value_at] =
                [NAME, VALUE].map(|down| pt(place.centre().x, place.y + down));
            let name = bold(PageCaps::SMALL, Theme::CYAN);
            canvas.text_fitted(name_at, name, room, shown.field.as_str());
            let value = bold(PageCaps::VALUE, Theme::WHITE);
            measured(canvas, value_at, value, room, &writing.field(shown));
        } else {
            let words = shown.map_or(FieldData::Off.as_str(), |shown| shown.field.as_str());
            let style = bold(PageCaps::ROW, Theme::WHITE);
            canvas.text_fitted(place.centre(), style, room, words);
        }
    }
}

/// Whether it is a value, and not a key for something.
const fn has_value(shown: &FieldView) -> bool {
    matches!(shown.field, Field::Data(_))
}

/// The arrow to true north.
fn arrow(canvas: &mut Canvas<'_>, at: Point, clockwise_rad: f32) {
    let corners = [
        pt(0.0, -22.0),
        pt(16.0, 19.0),
        pt(0.0, 11.0),
        pt(-16.0, 19.0),
    ];
    canvas.placed(at, clockwise_rad, |canvas| {
        canvas.edged_polygon(&corners, Theme::WHITE, 2.0, Theme::BLACK);
        let letter = bold(PageCaps::SMALL, Theme::BLACK);
        canvas.text(pt(0.0, 3.0), letter, "N");
    });
}

/// Where the scale of `page` begins, and its foot.
fn foot(page: &MapPageView) -> Point {
    let [alone, beside] = SCALE_ASIDE;
    if page.edit.is_some_and(|edit| edit.is_changed) {
        beside
    } else if page.edit.is_some() || page.pan.is_some() {
        alone
    } else {
        SCALE
    }
}

/// The scale with its length over it, and a word over that if the map has chosen it itself.
fn scale(canvas: &mut Canvas<'_>, page: &MapPageView) {
    let foot = foot(page);
    let (left, right) = (foot.x, foot.x + LENGTH);
    let ends = [
        pt(left, foot.y - END),
        foot,
        pt(right, foot.y),
        pt(right, foot.y - END),
    ];
    canvas.path(&ends, 4.6, Theme::BLACK);
    canvas.path(&ends, 2.0, Theme::WHITE);
    let at = pt(foot.x + LENGTH / 2.0, foot.y - 12.5);
    let style = bold(PageCaps::SMALL, Theme::WHITE);
    rimmed(canvas, at, style, page.range.as_str());
    if page.is_auto {
        rimmed(canvas, pt(at.x, at.y - 17.0), style, MapPageView::AUTO);
    }
}
