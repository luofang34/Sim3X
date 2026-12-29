//! The Home page and the pages of the system (sec. 1.7.2 and 16).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    HomeView, Line, SettingsView, SubKey, Switch, SystemKey, SystemPage, SystemView, Touch,
};

use super::keys::{Key, Look, Way};
use super::measured::measured;
use super::start::{check, database, part};
use super::writing::{Writing, in_lines};
use crate::faces::bold;

/// The title of a page.
pub(super) const TITLE: Point = pt(274.0, 14.0);
/// The keys of the Home page and of the System page.
const TILES: Rect = Rect::new(79.0, 29.0, 385.0, 214.0);
const TILE_GAP: f32 = 15.0;
/// How far apart their two rows are.
pub(super) const TILE_PITCH: f32 = (TILES.h + TILE_GAP) / 2.0;
/// What stands on the other pages, and how wide a key is that has the page to itself.
const BODY: Rect = Rect::new(78.0, 30.0, 392.0, 218.0);
const ALONE: [f32; 2] = [250.0, 330.0];
/// The page of the state of the system: the key over the part with the databases, and the keys
/// in that.
const SYSTEM_INFO: Rect = Rect::new(204.0, 34.0, 140.0, 72.0);
const DATABASE_INFO: Rect = Rect::new(82.0, 126.0, 384.0, 114.0);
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

/// Where the `nth` of `count` lines of `page` stands.
fn place(page: SystemPage, count: usize, nth: usize) -> Rect {
    match (page, nth) {
        (SystemPage::Main(SystemKey::SystemStatus), 0) => SYSTEM_INFO,
        (SystemPage::Main(SystemKey::SystemStatus), _) => {
            DATABASE_INFO.inset(14.0).cell([3, 1], [nth - 1, 0], 10.0)
        }
        (SystemPage::Main(SystemKey::Setup), _) => {
            BODY.inset(4.0).cell([3, 2], [nth % 3, nth / 3], 12.0)
        }
        // The kinds in two rows and the buffer in the middle under them (fig. 15-37).
        (SystemPage::Sub(SubKey::AirspaceOptions), _) => {
            let place = if nth < 6 { [nth % 3, nth / 3] } else { [1, 2] };
            BODY.inset(4.0).cell([3, 3], place, 10.0)
        }
        _ if count <= 3 => {
            let [narrow, _] = ALONE;
            let row = BODY.cell([1, 3], [0, nth], 10.0);
            Rect::centred(row.centre(), narrow, row.h)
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

/// The two arrows round a level, which has more room than a key.
fn arrows(row: Rect) -> [Rect; 3] {
    let [_, wide] = ALONE;
    let whole = Rect::centred(row.centre(), wide, row.h);
    let (left, rest) = whole.split_left(ARROW);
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
            Line::Switch(switch, name, is_on) => {
                let name = match switch {
                    Switch::Airspace(_) => two_names(name),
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
    title(canvas, &name(page.page));
    if page.page == SystemPage::Main(SystemKey::SystemStatus) {
        part(canvas, DATABASE_INFO, "Database Info");
    }
    for (nth, (place, line)) in lines(page).enumerate() {
        match line {
            Line::Level(name, percent, _) => {
                let [_, middle, _] = arrows(place);
                level(canvas, middle, name, &format!("{percent}%"));
            }
            Line::Light(light) => {
                let written = light.map_or("___%".to_owned(), |light| format!("{light}%"));
                level(canvas, place, "Level", &written);
            }
            Line::Clock(clock) => {
                let [day, time] = clock
                    .map_or(["__-___-__".to_owned(), "__:__:__".to_owned()], |it| {
                        [it.day.to_string(), it.to_string()]
                    });
                level(canvas, place, &day, &time);
            }
            Line::Words(name, words) => words_of(canvas, table(nth), name, words),
            Line::Unit(name, answers) => unit(canvas, table(nth), name, *answers),
            Line::Database(line) => database(canvas, table(nth).inset(4.0), line),
            Line::Page(_)
            | Line::Choice(..)
            | Line::Next(..)
            | Line::Switch(..)
            | Line::Amount(..) => {}
        }
    }
}

/// A name over a value.
fn level(canvas: &mut Canvas<'_>, over: Rect, name: &str, value: &str) {
    let middle = over.centre();
    let label = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(pt(middle.x, middle.y - 14.0), label, over.w - 8.0, name);
    let large = bold(PageCaps::VALUE, Theme::WHITE);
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

/// Another unit, and whether it answers (sec. 16.2).
fn unit(canvas: &mut Canvas<'_>, over: Rect, name: &str, answers: bool) {
    words_of(canvas, over, name, "");
    let at = pt(over.right() - 24.0, over.centre().y);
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
