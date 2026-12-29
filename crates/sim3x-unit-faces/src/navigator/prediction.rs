//! The page that tells whether satellites will be there, and those on which the crew chooses a day
//! and a time (sec. 14.3 and 14.4.1).

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{
    DatePart, DateView, PredictionResult, PredictionTouch, PredictionView, TimeOf, TimeView, Touch,
    UtilitiesView, UtilityKey, UtilityTouch, WhenTouch,
};

use super::entries::{self, EDGE, row, shown};
use super::keys::{Key, Look};
use super::measured::measured;
use super::pads;
use super::planning::{GAP, GRID, cell};
use super::settings::title;
use crate::faces::bold;

/// The keys for what is chosen, the line beside them and the frame with what comes of it
/// (fig. 14-13).
const CHOSEN: Rect = Rect::new(80.0, 26.0, 190.0, 220.0);
const LINE: Rect = Rect::new(277.0, 44.0, 1.0, 184.0);
const FRAME: Rect = Rect::new(286.0, 66.0, 184.0, 142.0);
const COMPUTE: Rect = Rect::new(296.0, 82.0, 164.0, 66.0);
/// How far the middle of the words under the key is from the top of the frame.
const RESULT: f32 = 114.0;
/// The room in a frame for the title of a list over its rows (fig. 14-19).
const HEAD: f32 = 24.0;
/// What is left between that and what stands in it.
const WITHIN: f32 = 5.0;
/// How far apart the rows of the list are.
pub(super) const LIST_PITCH: f32 = (GRID.h - 2.0 * WITHIN - HEAD + entries::GAP) / 3.0;
/// What stands for a value that is not known.
const NOTHING: &str = "______";

const fn touch(touch: PredictionTouch) -> Touch {
    Touch::Utility(UtilityTouch::Prediction(touch))
}

const fn when(touch: WhenTouch) -> Touch {
    Touch::Utility(UtilityTouch::When(touch))
}

pub(super) fn keys(page: &PredictionView) -> Vec<Key> {
    let place = |nth| CHOSEN.cell([1, 3], [0, nth], GAP);
    let name = PredictionView::WAYPOINT.to_owned();
    let look = match page.waypoint {
        Some(waypoint) => Look::Waypoint(name, waypoint),
        None => Look::Value(name, NOTHING.to_owned()),
    };
    let mut keys = vec![Key::new(place(0), look, touch(PredictionTouch::Waypoint))];
    let written = [
        page.date.map(|date| date.to_string()),
        page.time.map(|time| time.to_string()),
    ];
    let names = TimeOf::Arrival.names().into_iter().zip(written);
    let touches = [WhenTouch::Date, WhenTouch::Time];
    for (nth, ((name, value), does)) in names.zip(touches).enumerate() {
        let is_known = value.is_some();
        let value = value.unwrap_or_else(|| NOTHING.to_owned());
        let look = Look::Value(name.to_owned(), value);
        keys.push(Key::new(place(nth + 1), look, when(does)).working(is_known));
    }
    let [_, word] = PredictionView::NAMES;
    let compute = Key::words(COMPUTE, word, touch(PredictionTouch::Compute));
    keys.push(compute.working(page.can_compute));
    keys
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &PredictionView) {
    let name = UtilityKey::Prediction.as_str();
    title(canvas, &format!("{} - {name}", UtilitiesView::TITLE));
    canvas.fill(LINE, Theme::RULE);
    canvas.rounded(FRAME, 8.0, Some(Theme::BLACK), Some((EDGE, Theme::EDGE)));
    // The name stands in the edge of the frame.
    let [name, _] = PredictionView::NAMES;
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let at = pt(FRAME.x + 62.0, FRAME.y);
    let room = Rect::centred(at, canvas.width(style, name) + 8.0, 4.0);
    canvas.fill(room, Theme::BENEATH);
    canvas.text(at, style, name);
    // The colour of the words that say there are none is assumed.
    let ink = match page.result {
        PredictionResult::Unavailable => Theme::YELLOW,
        _ => Theme::GREEN,
    };
    let words = page.result.as_str().unwrap_or("____");
    let at = pt(FRAME.centre().x, FRAME.y + RESULT);
    measured(canvas, at, bold(PageCaps::ROW, ink), FRAME.w - 12.0, words);
}

/// The place of the key for a part of a day.
fn place_of(part: DatePart) -> Rect {
    let column = match part {
        DatePart::Day => 0,
        DatePart::Month => 1,
        DatePart::Year => 2,
    };
    cell(column, 1)
}

/// The list over that key.
fn list_at(part: DatePart) -> Rect {
    let key = place_of(part);
    Rect::new(key.x, GRID.y, key.w, GRID.h)
}

pub(super) fn keys_of_date(page: &DateView) -> Vec<Key> {
    let is_open = |part| page.list.is_some_and(|list| list.part == part);
    let mut keys: Vec<Key> = DatePart::ALL
        .into_iter()
        .filter(|part| !is_open(*part))
        .map(|part| {
            let [name, _] = part.names();
            let look = Look::Value(name.to_owned(), page.value(part).to_string());
            let key = Key::new(place_of(part), look, when(WhenTouch::Part(part)));
            key.working(page.list.is_none())
        })
        .collect();
    if let Some(list) = page.list {
        let (_, rows) = list_at(list.part).inset(WITHIN).split_top(HEAD);
        keys.extend(shown(&list.lines).map(|(nth, (value, is_chosen))| {
            let look = Look::Words(value.to_string(), is_chosen);
            let place = row(rows, list.lines.len(), nth);
            Key::new(place, look, when(WhenTouch::Line(nth)))
        }));
    }
    keys
}

pub(super) fn draw_date(canvas: &mut Canvas<'_>, page: &DateView) {
    let [name, _] = page.of.titles();
    title(canvas, name);
    let Some(list) = page.list else {
        return;
    };
    let window = list_at(list.part);
    canvas.rounded(window, 6.0, Some(Theme::BLACK), Some((EDGE, Theme::EDGE)));
    let (head, _) = window.inset(WITHIN).split_top(HEAD);
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let [_, name] = list.part.names();
    canvas.text_fitted(head.centre(), style, head.w, name);
}

pub(super) fn keys_of_time(page: &TimeView) -> Vec<Key> {
    let mut keys = pads::digits();
    if page.is_after_noon.is_some() {
        keys.push(pads::round(pads::upper(0), "AM/PM", Touch::OtherSide));
    }
    keys
}

pub(super) fn draw_time(canvas: &mut Canvas<'_>, page: &TimeView) {
    let [_, name] = page.of.titles();
    let written = page.entry.value().map_or_else(
        || "__:__".to_owned(),
        |row| {
            let row = row as u32;
            format!("{:02}:{:02}", row / 100, row % 100)
        },
    );
    let written = format!("{written} {}", page.zone);
    pads::entry(canvas, name, &written, page.entry.is_changed());
}
