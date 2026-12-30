//! The pages of the utilities (sec. 14).

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{TimersView, Touch, TripTouch, TripView, UtilitiesView, UtilityTouch};

use super::air;
use super::checklists;
use super::descent;
use super::fuel_plan;
use super::keys::{Key, Look};
use super::logs;
use super::measured::measured;
use super::pads;
use super::planning;
use super::prediction;
use super::reminders;
use super::settings::{tiles, title};
use super::trip_plan;
use super::writing::{Writing, in_lines};
use crate::faces::bold;

/// The window with the timer, its four keys and the room for its time (fig. 14-11).
const WINDOW: Rect = Rect::new(74.0, 32.0, 400.0, 172.0);
const KEYS: Rect = Rect::new(84.0, 42.0, 206.0, 152.0);
const GAP: f32 = 8.0;
const TIME: Rect = Rect::new(298.0, 42.0, 170.0, 152.0);

/// The windows of the trip and of the departure, and what stands in each beside its left and its
/// upper edge: the two keys and the room for its time (fig. 14-12).
const WINDOWS: [Rect; 2] = [
    Rect::new(80.0, 44.0, 389.0, 86.0),
    Rect::new(80.0, 150.0, 389.0, 86.0),
];
const START: Rect = Rect::new(8.0, 8.0, 112.0, 70.0);
const RESET: Rect = Rect::new(128.0, 8.0, 90.0, 70.0);
const SHOWN: Rect = Rect::new(224.0, 8.0, 160.0, 70.0);

const fn touch(touch: UtilityTouch) -> Touch {
    Touch::Utility(touch)
}

pub(super) fn keys(page: &UtilitiesView, writing: &Writing) -> Vec<Key> {
    match page {
        UtilitiesView::Menu(rows) => {
            tiles(rows, |key| (key.as_str(), touch(UtilityTouch::Key(key))))
        }
        UtilitiesView::Descent(page) => descent::keys(page, writing),
        UtilitiesView::Timers(page) => of_timers(page),
        UtilitiesView::Preset(_) => pads::digits(),
        UtilitiesView::Trip(page) => of_trip(page),
        UtilitiesView::Air(page) => air::keys(page, writing),
        UtilitiesView::AirEntry(input, entry, _) => air::keys_of_entry(*input, entry),
        UtilitiesView::AirResults(_) => Vec::new(),
        UtilitiesView::Fuel(page) => fuel_plan::keys(page, writing),
        UtilitiesView::Stretch(page) => planning::keys_of_list(page),
        UtilitiesView::Prediction(page) => prediction::keys(page),
        UtilitiesView::Reminders(page) => reminders::keys(page),
        UtilitiesView::Checklists(page) => checklists::keys(page),
        UtilitiesView::Logs(_) => Vec::new(),
        UtilitiesView::Date(page) => prediction::keys_of_date(page),
        UtilitiesView::Time(page) => prediction::keys_of_time(page),
        UtilitiesView::TripPlan(page) => trip_plan::keys(page, writing),
    }
}

const fn within(window: Rect, part: Rect) -> Rect {
    Rect::new(window.x + part.x, window.y + part.y, part.w, part.h)
}

fn of_trip(page: &TripView) -> Vec<Key> {
    let rows = [
        (
            page.timer_start,
            TripTouch::TimerStart,
            TripTouch::ResetTimer,
        ),
        (
            page.departure_start,
            TripTouch::DepartureStart,
            TripTouch::ResetTime,
        ),
    ];
    let mut keys = Vec::new();
    for ((window, [_, back]), (start, chooses, resets)) in
        WINDOWS.into_iter().zip(TripView::NAMES).zip(rows)
    {
        let look = Look::Value(TripView::START.to_owned(), start.as_str().to_owned());
        let chooses = touch(UtilityTouch::Trip(chooses));
        keys.push(Key::new(within(window, START), look, chooses));
        let resets = touch(UtilityTouch::Trip(resets));
        keys.push(Key::words(within(window, RESET), in_lines(back), resets));
    }
    keys
}

fn of_timers(page: &TimersView) -> Vec<Key> {
    let place = |column, row| KEYS.cell([2, 2], [column, row], GAP);
    let [direction, preset, _] = TimersView::NAMES;
    let [run, back] = page.words();
    let value = |row, name: &str, value: String, does| {
        Key::new(
            place(0, row),
            Look::Value(name.to_owned(), value),
            touch(does),
        )
    };
    vec![
        value(
            0,
            direction,
            page.direction.as_str().to_owned(),
            UtilityTouch::Direction,
        ),
        value(1, preset, page.preset.to_string(), UtilityTouch::Preset),
        Key::words(place(1, 0), run, touch(UtilityTouch::Run)).working(page.can_run),
        Key::words(place(1, 1), in_lines(back), touch(UtilityTouch::Return)),
    ]
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &UtilitiesView, writing: &Writing) {
    match page {
        UtilitiesView::Menu(_) => title(canvas, UtilitiesView::TITLE),
        UtilitiesView::Descent(page) => descent::draw(canvas, page, writing),
        UtilitiesView::Timers(page) => {
            title(canvas, TimersView::TITLE);
            let [.., name] = TimersView::NAMES;
            timed(canvas, WINDOW, TIME, name, &page.time.to_string());
        }
        UtilitiesView::Preset(entry) => {
            let [_, name, _] = TimersView::NAMES;
            reminders::duration(canvas, name, entry);
        }
        UtilitiesView::Air(page) => air::draw(canvas, page, writing),
        UtilitiesView::AirEntry(input, number, is_minus) => {
            air::entry(canvas, *input, number, *is_minus, writing);
        }
        UtilitiesView::AirResults(page) => air::results(canvas, page, writing),
        UtilitiesView::Fuel(page) => fuel_plan::draw(canvas, page, writing),
        UtilitiesView::Stretch(page) => title(canvas, page.title()),
        UtilitiesView::Prediction(page) => prediction::draw(canvas, page),
        UtilitiesView::Reminders(page) => reminders::draw(canvas, page),
        UtilitiesView::Checklists(page) => checklists::draw(canvas, page),
        UtilitiesView::Logs(page) => logs::draw(canvas, page),
        UtilitiesView::Date(page) => prediction::draw_date(canvas, page),
        UtilitiesView::Time(page) => prediction::draw_time(canvas, page),
        UtilitiesView::TripPlan(page) => trip_plan::draw(canvas, page, writing),
        UtilitiesView::Trip(page) => {
            title(canvas, TimersView::TITLE);
            let departure = page.departure.map(|time| time.to_string());
            let times = [
                page.time.to_string(),
                departure.unwrap_or_else(|| "__:__".to_owned()),
            ];
            for ((window, [name, _]), time) in WINDOWS.into_iter().zip(TripView::NAMES).zip(times) {
                timed(canvas, window, within(window, SHOWN), name, &time);
            }
        }
    }
}

/// A window with a time in `room`, and over it its name.
fn timed(canvas: &mut Canvas<'_>, window: Rect, room: Rect, name: &str, time: &str) {
    canvas.rounded(window, 8.0, Some(Theme::BLACK), Some((2.0, Theme::EDGE)));
    let middle = room.centre();
    let label = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(pt(middle.x, middle.y - 22.0), label, room.w, name);
    let value = bold(PageCaps::DIALLED, Theme::WHITE);
    measured(canvas, pt(middle.x, middle.y + 8.0), value, room.w, time);
}
