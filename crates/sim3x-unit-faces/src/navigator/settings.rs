//! The Home page and the pages of the system (sec. 1.7.2 and 15).

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{
    HomeView, Line, SettingsView, SubKey, Switch, SystemKey, SystemPage, SystemView, Touch,
};

use super::entries::{self, ROWS, frame, row};
use super::keys::{Key, Look, Way};
use super::measured::measured;
use super::slider::Window;
use super::start::{check, database, part, part_with_name_in_the_middle};
use super::writing::{Writing, in_lines};
use crate::faces::bold;

/// The title of a page.
pub(super) const TITLE: Point = pt(274.0, 14.0);
/// The keys of the Home page and of the System page.
const TILES: Rect = Rect::new(79.0, 29.0, 385.0, 214.0);
const TILE_GAP: f32 = 15.0;
/// Their window. The slider stands at the edge of the page (fig. 15-1).
pub(super) const ROWS_OF_TILES: Window = Window {
    rows: TILES,
    gap: TILE_GAP,
    beside: 8.0,
};
/// What stands on the other pages, and how wide a key is that has a row to itself.
const BODY: Rect = Rect::new(78.0, 30.0, 392.0, 218.0);
const ALONE: f32 = 250.0;
/// The page of the state of the system: the key over the part with the databases, and the keys
/// in that.
const SYSTEM_INFO: Rect = Rect::new(204.0, 34.0, 140.0, 72.0);
const DATABASE_INFO: Rect = Rect::new(82.0, 126.0, 384.0, 114.0);
/// The frames round the lines of the two pages whose keys are a list (fig. 15-7 and 15-41).
const UNITS: Rect = Rect::new(114.0, 28.0, 320.0, 220.0);
const PROVIDERS: Rect = Rect::new(134.0, 28.0, 280.0, 220.0);
/// What is left between such a frame and its keys, at the sides and over them.
const WITHIN: [f32; 2] = [16.0, 5.0];
/// How far their slider is from them, inside the frame (fig. 15-41).
const SLIDER: f32 = 11.0;
/// The part of a row that tells whether a unit answers (fig. 15-9).
const STATUS: f32 = 84.0;
/// The part of the page 'Alerts' for the arrival, and the key under it (fig. 15-35).
const ARRIVAL: Rect = Rect::new(118.0, 46.0, 312.0, 92.0);
const OPTIONS: Rect = Rect::new(188.0, 166.0, 172.0, 64.0);
/// What the page 'Audio' has, and the page 'Backlight' under the light (fig. 15-52 and 15-54).
const VOLUME: Rect = Rect::new(107.0, 48.0, 334.0, 78.0);
const LIGHT: Rect = Rect::new(140.0, 36.0, 268.0, 62.0);
const OFFSET: Rect = Rect::new(140.0, 110.0, 268.0, 74.0);
/// The key of the page 'User Fields', and the two lines over it (fig. 15-39).
const RESTORE: Rect = Rect::new(204.0, 130.0, 140.0, 60.0);
const LINES_OVER_RESTORE: [f32; 2] = [58.0, 82.0];
/// The two parts of the page about the unit: its own numbers, and under them the versions, which
/// have no more room than this (fig. 15-5).
const NUMBERS: Rect = Rect::new(84.0, 32.0, 380.0, 60.0);
const VERSIONS: Rect = Rect::new(84.0, 100.0, 380.0, 148.0);
/// How high a line is that is no key.
const LINE: f32 = 27.0;
/// How wide the keys with an arrow are.
const ARROW: f32 = 62.0;

pub(super) fn title(canvas: &mut Canvas<'_>, words: &str) {
    let style = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(TITLE, style, 380.0, words);
}

/// The keys of two rows.
pub(super) fn tiles<K: Copy, const COLUMNS: usize>(
    rows: &[[Option<K>; COLUMNS]; 2],
    key: impl Fn(K) -> (&'static str, Touch),
) -> Vec<Key> {
    let mut keys = Vec::new();
    for (row, tiles) in rows.iter().enumerate() {
        for (column, tile) in tiles.iter().enumerate() {
            if let Some(tile) = tile {
                let (words, touch) = key(*tile);
                let place = TILES.cell([COLUMNS, 2], [column, row], TILE_GAP);
                keys.push(Key::words(place, in_lines(words), touch));
            }
        }
    }
    keys
}

pub(super) fn of_home(page: &HomeView) -> Vec<Key> {
    tiles(&page.rows, |key| (key.as_str(), Touch::Home(key)))
}

pub(super) fn of_system(page: &SystemView) -> Vec<Key> {
    tiles(&page.rows, |key| (key.as_str(), Touch::System(key)))
}

/// The frame round the keys of `page`, if they are a list.
const fn listed(page: SystemPage) -> Option<Rect> {
    match page {
        SystemPage::Main(SystemKey::Units) => Some(UNITS),
        SystemPage::Sub(SubKey::Providers) => Some(PROVIDERS),
        _ => None,
    }
}

/// The window of the lines of `page`, if they are a list.
pub(super) fn window(page: SystemPage) -> Window {
    let Some(frame) = listed(page) else {
        return Window::of(ROWS);
    };
    let [beside, over] = WITHIN;
    let (wide, high) = (frame.w - 2.0 * beside, frame.h - 2.0 * over);
    Window {
        beside: SLIDER,
        ..Window::of(Rect::new(frame.x + beside, frame.y + over, wide, high))
    }
}

/// The part of the page about the unit with the versions, as high as `count` lines need it.
fn versions(count: usize) -> Rect {
    let high = LINE * count.saturating_sub(2) as f32 + 6.0;
    Rect::new(VERSIONS.x, VERSIONS.y, VERSIONS.w, high.min(VERSIONS.h))
}

/// Where the `nth` of `count` lines of `page` stands.
fn place(page: SystemPage, count: usize, nth: usize) -> Rect {
    if let Some(in_view) = page.in_view() {
        return row(window(page).rows, in_view, nth);
    }
    match (page, nth) {
        (SystemPage::Main(SystemKey::SystemStatus), 0) => SYSTEM_INFO,
        (SystemPage::Main(SystemKey::SystemStatus), _) => {
            DATABASE_INFO.inset(14.0).cell([3, 1], [nth - 1, 0], 10.0)
        }
        (SystemPage::Main(SystemKey::Setup), _) => {
            BODY.inset(4.0).cell([3, 2], [nth % 3, nth / 3], 12.0)
        }
        (SystemPage::Main(SystemKey::Alerts), 0 | 1) => {
            ARRIVAL.inset(12.0).cell([2, 1], [nth, 0], 18.0)
        }
        (SystemPage::Main(SystemKey::Alerts), _) => OPTIONS,
        (SystemPage::Main(SystemKey::Audio), _) => VOLUME,
        (SystemPage::Main(SystemKey::Backlight), 0) => LIGHT,
        (SystemPage::Main(SystemKey::Backlight), _) => OFFSET,
        (SystemPage::Main(SystemKey::UserFields), _) => RESTORE,
        (SystemPage::Sub(SubKey::SystemInfo), 0 | 1) => {
            NUMBERS.inset(3.0).cell([1, 2], [0, nth], 0.0)
        }
        (SystemPage::Sub(SubKey::SystemInfo), _) => {
            versions(count)
                .inset(3.0)
                .cell([1, count - 2], [0, nth - 2], 0.0)
        }
        // The kinds in two rows and the buffer in the middle under them (fig. 15-37).
        (SystemPage::Sub(SubKey::AirspaceOptions), _) => {
            let place = if nth < 6 { [nth % 3, nth / 3] } else { [1, 2] };
            BODY.inset(4.0).cell([3, 3], place, 10.0)
        }
        (SystemPage::Sub(SubKey::Radios), 0 | 1) if count == 4 => BODY.cell([2, 3], [nth, 0], 10.0),
        (SystemPage::Sub(SubKey::Radios), _) if count == 4 => {
            let row = BODY.cell([1, 3], [0, nth - 1], 10.0);
            Rect::centred(row.centre(), OFFSET.w, row.h)
        }
        _ if count <= 3 => {
            let row = BODY.cell([1, 3], [0, nth], 10.0);
            Rect::centred(row.centre(), ALONE, row.h)
        }
        _ => BODY.cell([2, 4], [nth % 2, nth / 2], 6.0),
    }
}

fn lines(page: &SettingsView) -> impl Iterator<Item = (Rect, &Line)> {
    let count = page.lines.iter().flatten().count();
    let lines = page.lines.iter().flatten().enumerate();
    lines.map(move |(nth, line)| (place(page.page, count, nth), line))
}

/// The line `nth` of a table.
fn table(nth: usize) -> Rect {
    Rect::new(BODY.x, BODY.y + LINE * nth as f32, BODY.w, LINE).inset(1.0)
}

/// The two arrows within the frame round a level, and the room between them.
fn arrows(within: Rect) -> [Rect; 3] {
    let (left, rest) = within.inset(4.0).split_left(ARROW);
    let (middle, right) = rest.split_left(rest.w - ARROW);
    [left, middle, right]
}

pub(super) fn of_page(page: &SettingsView, writing: &Writing) -> Vec<Key> {
    let mut keys = Vec::new();
    for (place, line) in lines(page) {
        let value = |name: &str, value: String, touch| {
            Key::new(place, Look::Value(name.to_owned(), value), touch)
        };
        match line {
            Line::Page(key) => {
                keys.push(Key::words(place, in_lines(key.as_str()), Touch::Sub(*key)));
            }
            Line::Choice(setting, name, words) => {
                keys.push(value(name, (*words).to_owned(), Touch::Setting(*setting)));
            }
            Line::Next(switch, name, words) => {
                keys.push(value(name, (*words).to_owned(), Touch::Switch(*switch)));
            }
            Line::Restore => {
                let touch = Touch::Switch(Switch::UsualField);
                keys.push(Key::words(place, "Restore\nDefaults", touch));
            }
            Line::Switch(switch, name, is_on) => {
                let name = match switch {
                    Switch::Airspace(_) => two_names(name),
                    Switch::TakesPlans => in_lines(name),
                    _ => (*name).to_owned(),
                };
                let look = Look::Switch(name, *is_on);
                keys.push(Key::new(place, look, Touch::Switch(*switch)));
            }
            Line::Amount(amount, name, number, can_edit) => {
                let written = writing.amount(*amount, Some(*number), *number < 0.0);
                keys.push(value(name, written, Touch::Amount(*amount)).working(*can_edit));
            }
            Line::Level(_, _, [less, more]) => {
                let [left, _, right] = arrows(place);
                let arrow = |place, way, is_up| {
                    Key::new(place, Look::Arrow(way, ""), Touch::Arrow { is_up })
                };
                keys.push(arrow(left, Way::Left, false).working(*less));
                keys.push(arrow(right, Way::Right, true).working(*more));
            }
            Line::Light(_)
            | Line::Clock(_)
            | Line::Words(..)
            | Line::Unit(..)
            | Line::Database(_) => {}
        }
    }
    keys
}

/// A kind of airspace, whose key is too narrow for both of its names in one line (fig. 15-37).
fn two_names(words: &str) -> String {
    match words.split_once(" / ") {
        Some((first, second)) => format!("{first} /\n{second}"),
        None => in_lines(words),
    }
}

/// What the page is called. The guide calls some by more than the name of their key.
pub(super) fn name(page: SystemPage) -> String {
    match page {
        SystemPage::Main(key @ SystemKey::ExternalUnits) => key.as_str().to_owned(),
        SystemPage::Main(key) => format!("System - {}", key.as_str()),
        SystemPage::Sub(
            key @ (SubKey::Course | SubKey::DateTime | SubKey::NearestAirport | SubKey::Radios),
        ) => format!("System - Setup {}", key.as_str()),
        SystemPage::Sub(SubKey::SystemInfo) => "System - System Info".to_owned(),
        SystemPage::Sub(
            key @ (SubKey::ActiveDatabases | SubKey::StandbyDatabases | SubKey::Conflicts),
        ) => format!("System - Databases: {}", key.as_str()),
        SystemPage::Sub(SubKey::Providers) => "SBAS Providers".to_owned(),
        SystemPage::Sub(SubKey::AirspaceOptions) => "System - Airspace Alerts".to_owned(),
    }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &SettingsView) {
    let name = name(page.page);
    if page.page == SystemPage::Main(SystemKey::ExternalUnits) {
        entries::title(canvas, &name);
        let heading = bold(PageCaps::LABEL, Theme::WHITE);
        canvas.text(pt(status(ROWS), TITLE.y), heading, "Status");
    } else {
        title(canvas, &name);
    }
    frames(canvas, page);
    for (nth, (place, line)) in lines(page).enumerate() {
        match line {
            Line::Level(name, percent, _) if page.page == SystemPage::Main(SystemKey::Audio) => {
                part_with_name_in_the_middle(canvas, place, name);
                let [_, middle, _] = arrows(place);
                volume(canvas, middle, *percent);
            }
            Line::Level(name, percent, _) => {
                frame(canvas, place);
                let [_, middle, _] = arrows(place);
                let written = format!("{:.1}%", f32::from(*percent));
                level(canvas, middle, [name, &written], Theme::CYAN);
            }
            Line::Light(light) => {
                let written = light.map_or("___%".to_owned(), |light| format!("{light}%"));
                level(canvas, place, ["Level", &written], Theme::WHITE);
            }
            Line::Clock(clock) => {
                let [day, time] = clock
                    .map_or(["__-___-__".to_owned(), "__:__:__".to_owned()], |it| {
                        [it.day.to_string(), it.to_string()]
                    });
                level(canvas, place, [&day, &time], Theme::WHITE);
            }
            Line::Words(name, words) => words_of(canvas, place, &format!("{name}:"), words),
            Line::Unit(name, answers) => unit(canvas, place, name, *answers),
            Line::Database(line) => database(canvas, table(nth).inset(4.0), line),
            Line::Restore => {
                let words = ["Touch the field at the right", "to choose what it shows"];
                let style = bold(PageCaps::ROW, Theme::WHITE);
                for (y, line) in LINES_OVER_RESTORE.into_iter().zip(words) {
                    canvas.text_fitted(pt(TITLE.x, y), style, BODY.w - 16.0, line);
                }
            }
            Line::Page(_)
            | Line::Choice(..)
            | Line::Next(..)
            | Line::Switch(..)
            | Line::Amount(..) => {}
        }
    }
}

/// The frames of the parts of `page`.
fn frames(canvas: &mut Canvas<'_>, page: &SettingsView) {
    match page.page {
        SystemPage::Main(SystemKey::SystemStatus) => part(canvas, DATABASE_INFO, "Database Info"),
        SystemPage::Main(SystemKey::Alerts) => part(canvas, ARRIVAL, "Arrival Alert"),
        SystemPage::Sub(SubKey::SystemInfo) => {
            frame(canvas, NUMBERS);
            frame(canvas, versions(page.lines.iter().flatten().count()));
        }
        other => {
            if let Some(over) = listed(other) {
                frame(canvas, over);
            }
        }
    }
}

/// How loud the click is, as a wedge that is lit so far (fig. 15-52).
fn volume(canvas: &mut Canvas<'_>, over: Rect, percent: i16) {
    let wedge = Rect::new(over.x + 20.0, over.y + 10.0, over.w - 40.0, over.h - 14.0);
    let foot = |part: f32| pt(wedge.x + wedge.w * part, wedge.bottom());
    let edge = |part: f32| pt(wedge.x + wedge.w * part, wedge.bottom() - wedge.h * part);
    let part = f32::from(percent) / 100.0;
    let rest = [foot(part), foot(1.0), edge(1.0), edge(part)];
    canvas.polygon(&rest, Theme::DISABLED_BUTTON);
    canvas.polygon(&[foot(0.0), foot(part), edge(part)], Theme::FOCUS);
    let style = bold(PageCaps::ROW, Theme::CYAN);
    let at = pt(wedge.x + 0.14 * wedge.w, wedge.y + 0.24 * wedge.h);
    canvas.text(at, style, &format!("{percent}%"));
}

/// A name over a value, which is written in `ink`.
fn level(canvas: &mut Canvas<'_>, over: Rect, [name, value]: [&str; 2], ink: Rgba8) {
    let middle = over.centre();
    let label = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(pt(middle.x, middle.y - 14.0), label, over.w - 8.0, name);
    let large = bold(PageCaps::VALUE, ink);
    measured(
        canvas,
        pt(middle.x, middle.y + 13.0),
        large,
        over.w - 8.0,
        value,
    );
}

fn words_of(canvas: &mut Canvas<'_>, over: Rect, name: &str, words: &str) {
    let y = over.centre().y;
    let label = bold(PageCaps::LABEL, Theme::LABEL).left();
    let half = over.w / 2.0 - 12.0;
    canvas.text_fitted(pt(over.x + 8.0, y), label, half, name);
    let value = bold(PageCaps::LABEL, Theme::WHITE).right();
    measured(canvas, pt(over.right() - 8.0, y), value, half, words);
}

/// The middle of the part of `rows` that tells whether a unit answers.
fn status(rows: Rect) -> f32 {
    rows.right() - STATUS / 2.0
}

/// Another unit, and whether it answers (sec. 15.3).
fn unit(canvas: &mut Canvas<'_>, over: Rect, name: &str, answers: bool) {
    frame(canvas, over);
    let (left, middle) = (over.x + 12.0, over.centre().y);
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    canvas.text_fitted(pt(left, middle), style, over.w - STATUS - 24.0, name);
    let line = over.right() - STATUS;
    let ends = [pt(line, over.y + 8.0), pt(line, over.bottom() - 8.0)];
    canvas.path(&ends, entries::EDGE, Theme::RULE);
    let at = pt(status(over), middle);
    if answers {
        return check(canvas, at);
    }
    for way in [-1.0, 1.0] {
        let ends = [
            pt(at.x - 7.0, at.y - 7.0 * way),
            pt(at.x + 7.0, at.y + 7.0 * way),
        ];
        canvas.path(&ends, 3.0, Theme::RED);
    }
}
