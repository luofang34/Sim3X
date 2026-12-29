//! The page for density altitude, true airspeed and winds (sec. 14.6).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    AirInput, AirResultsView, AirTouch, AirView, NumberEntry, Touch, UtilityTouch,
};

use super::keys::{Key, Look};
use super::pads;
use super::settings::title;
use super::writing::{Writing, angle};
use crate::faces::bold;

/// The page in three columns and three rows (fig. 14-39).
const GRID: Rect = Rect::new(76.0, 24.0, 396.0, 222.0);
const GAP: f32 = 6.0;
/// How far the name and the value stand over and under the middle of their place.
const NAME: f32 = 16.0;
const VALUE: f32 = 12.0;
/// The middles of what is worked out (fig. 14-40).
const RESULTS: [Point; 4] = [
    pt(184.0, 66.0),
    pt(362.0, 66.0),
    pt(184.0, 126.0),
    pt(362.0, 126.0),
];
const ALONG: Point = pt(273.0, 186.0);
const RESULT: f32 = 170.0;
const ALONG_WIDE: f32 = 300.0;

const fn touch(touch: AirTouch) -> Touch {
    Touch::Utility(UtilityTouch::Air(touch))
}

fn cell(column: usize, row: usize) -> Rect {
    GRID.cell([3, 3], [column, row], GAP)
}

fn place(input: AirInput) -> Rect {
    let [column, row] = match input {
        AirInput::PressureAltitude | AirInput::IndicatedAltitude => [1, 0],
        AirInput::Setting => [2, 0],
        AirInput::Airspeed => [1, 1],
        AirInput::Temperature => [2, 1],
        AirInput::Track => [0, 2],
        AirInput::Heading => [1, 2],
        AirInput::GroundSpeed => [2, 2],
    };
    cell(column, row)
}

pub(super) fn keys(page: &AirView, writing: &Writing) -> Vec<Key> {
    let look = Look::Switch(AirView::SENSORS.to_owned(), page.uses_sensors);
    let switch = Key::new(cell(0, 1), look, touch(AirTouch::Sensors));
    let entered = page.values.iter().flatten().filter(|_| !page.uses_sensors);
    let entered = entered.map(|(input, value)| {
        let name = input.as_str().to_owned();
        let look = Look::Value(name, writing.of_air(*input, *value, false));
        Key::new(place(*input), look, touch(AirTouch::Input(*input)))
    });
    core::iter::once(switch).chain(entered).collect()
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &AirView, writing: &Writing) {
    title(canvas, AirView::TITLE);
    let over = cell(0, 0);
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    for (line, words) in AirView::PLANNING.into_iter().enumerate() {
        let down = (line as f32 - 1.0) * PageCaps::ROW * 1.5;
        let at = pt(over.centre().x, over.centre().y + down);
        canvas.text_fitted(at, style, over.w, words);
    }
    let told = page.values.iter().flatten().filter(|_| page.uses_sensors);
    for (input, value) in told {
        let place = place(*input);
        let value = writing.of_air(*input, *value, false);
        named(canvas, place.centre(), place.w, input.as_str(), &value);
    }
}

/// A value with its name over it.
fn named(canvas: &mut Canvas<'_>, middle: Point, room: f32, name: &str, value: &str) {
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    canvas.text_fitted(pt(middle.x, middle.y - NAME), style, room, name);
    let style = bold(PageCaps::VALUE, Theme::WHITE);
    canvas.text_fitted(pt(middle.x, middle.y + VALUE), style, room, value);
}

pub(super) fn results(canvas: &mut Canvas<'_>, page: &AirResultsView, writing: &Writing) {
    title(canvas, AirView::TITLE);
    let (from, knots) = page.wind.unzip();
    let values = [
        writing.height_or_dashes(page.density_ft),
        writing.speed_or_dashes(page.true_kt),
        angle(from),
        writing.speed_or_dashes(knots),
    ];
    for ((middle, name), value) in RESULTS.into_iter().zip(AirResultsView::NAMES).zip(values) {
        named(canvas, middle, RESULT, name, &value);
    }
    let along = writing.speed_or_dashes(page.head_kt.map(f64::abs));
    named(canvas, ALONG, ALONG_WIDE, page.along(), &along);
}

/// The keypad for a value (fig. 14-41 to 14-47).
pub(super) fn keys_of_entry(input: AirInput, number: &NumberEntry) -> Vec<Key> {
    let mut keys = pads::digits();
    if input.has_sides() {
        keys.push(pads::round(pads::upper(0), "+/-", Touch::OtherSide));
    }
    if number.has_point() {
        keys.push(pads::point());
    }
    keys
}

pub(super) fn entry(
    canvas: &mut Canvas<'_>,
    input: AirInput,
    number: &NumberEntry,
    is_minus: bool,
    writing: &Writing,
) {
    let value = writing.of_air(input, number.value(), is_minus);
    pads::entry(canvas, input.as_str(), &value, number.is_changed());
}
