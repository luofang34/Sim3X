//! The pages of the start (sec. 1.6), and the window with the capacities (sec. 1.6.3).

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{
    CapacitiesView, DatabaseLine, DatabasesView, FuelField, FuelKey, Ink, Screen, SelfTestLine,
    SelfTestView, StartPicture, Touch, UpdatesView,
};

use super::PLACE;
use super::column::colour;
use super::keys::{Key, Look};
use super::writing::{degrees, fuel};
use crate::faces::bold;

/// The two parts of the page with the databases, and the first and the pitch of their lines.
const SOFTWARE: Rect = Rect::new(78.0, 16.0, 392.0, 64.0);
const DATABASES: Rect = Rect::new(78.0, 100.0, 392.0, 148.0);
const FIRST_LINE: f32 = 118.0;
const LINE: f32 = 16.5;
/// The databases to choose from.
const OFFERED: Rect = Rect::new(80.0, 28.0, 388.0, 220.0);
/// The table with the test values: its edge, its columns and its rows.
const TEST: Rect = Rect::new(78.0, 14.0, 392.0, 100.0);
const COLUMNS: [[f32; 2]; 2] = [[96.0, 176.0], [300.0, 384.0]];
const ROW: [f32; 2] = [36.0, 20.0];
/// The two keys under it, and those in the window with the capacities.
const FUEL: Rect = Rect::new(98.0, 124.0, 352.0, 64.0);
const WINDOW: Rect = Rect::new(82.0, 118.0, 384.0, 130.0);
const CAPACITIES: Rect = Rect::new(100.0, 170.0, 348.0, 62.0);
const EDGE: f32 = 1.5;

/// The first picture. The figure of the guide is the maker's, so the arrangement is ours.
pub(super) fn picture(canvas: &mut Canvas<'_>, picture: &StartPicture) {
    let whole = Rect::new(0.0, 0.0, PLACE.w, PLACE.h);
    canvas.fill(whole, Theme::BLACK);
    let x = whole.centre().x;
    let product = picture.product;
    let name = bold(PageCaps::BANNER, Theme::WHITE);
    canvas.text_fitted(pt(x, 86.0), name, 520.0, product.name);
    let small = bold(PageCaps::SMALL, Theme::LABEL);
    canvas.text_fitted(pt(x, 140.0), small, 560.0, product.copyright);
    let prompt = bold(PageCaps::TITLE, Theme::CYAN);
    canvas.text(pt(x, 206.0), prompt, StartPicture::PROMPT);
    if picture.is_testing {
        canvas.text(pt(x, 244.0), small.coloured(Theme::YELLOW), "TEST");
    }
}

/// The screen while it is cleaned (fig. 14-48).
pub(super) fn cleaning(canvas: &mut Canvas<'_>) {
    let whole = Rect::new(0.0, 0.0, PLACE.w, PLACE.h);
    canvas.fill(whole, Theme::BLACK);
    let sizes = [PageCaps::VALUE, PageCaps::LABEL];
    for ((words, size), y) in Screen::CLEANING.into_iter().zip(sizes).zip([88.0, 173.0]) {
        canvas.text(pt(whole.centre().x, y), bold(size, Theme::WHITE), words);
    }
}

/// A part of a page, with its name at the left on its edge.
pub(super) fn part(canvas: &mut Canvas<'_>, over: Rect, name: &str) {
    named_on_its_edge(canvas, over, name, |_| over.x + 16.0);
}

/// The same with its name in the middle.
pub(super) fn part_with_name_in_the_middle(canvas: &mut Canvas<'_>, over: Rect, name: &str) {
    named_on_its_edge(canvas, over, name, |wide| over.centre().x - wide / 2.0);
}

/// `left` tells where a name begins that is so wide.
fn named_on_its_edge(canvas: &mut Canvas<'_>, over: Rect, name: &str, left: impl Fn(f32) -> f32) {
    canvas.rounded(over, 6.0, Some(Theme::BLACK), Some((EDGE, Theme::EDGE)));
    let style = bold(PageCaps::LABEL, Theme::WHITE).left();
    let wide = canvas.width(style, name).min(over.w - 32.0);
    let at = pt(left(wide), over.y);
    let beneath = Rect::new(at.x - 4.0, at.y - 8.0, wide + 8.0, 16.0);
    canvas.fill(beneath, Theme::BENEATH);
    canvas.text_fitted(at, style, over.w - 32.0, name);
}

pub(super) fn databases(canvas: &mut Canvas<'_>, page: &DatabasesView) {
    let [software, databases] = DatabasesView::TITLES;
    part(canvas, SOFTWARE, software);
    part(canvas, DATABASES, databases);
    let y = SOFTWARE.centre().y;
    let given = [
        ("SW Version:", page.software),
        ("GPS Version:", page.receiver_software),
    ];
    for ((name, version), x) in given.into_iter().zip([96.0, 290.0]) {
        let style = bold(PageCaps::LABEL, Theme::LABEL).left();
        canvas.text(pt(x, y), style, name);
        let value = style.coloured(Theme::WHITE);
        canvas.text_fitted(pt(x + 104.0, y), value, 70.0, version);
    }
    for (nth, line) in page.lines.iter().flatten().enumerate() {
        let middle = FIRST_LINE + LINE * nth as f32;
        database(
            canvas,
            Rect::new(90.0, middle - LINE / 2.0, 370.0, LINE),
            line,
        );
    }
}

/// A database in one line: its name, its cycle and until when it holds.
pub(super) fn database(canvas: &mut Canvas<'_>, over: Rect, line: &DatabaseLine) {
    let y = over.centre().y;
    let style = bold(PageCaps::LABEL, colour(line.ink)).left();
    let [cycle, until] = [over.x + over.w * 0.31, over.x + over.w * 0.46];
    canvas.text_fitted(
        pt(over.x, y),
        style,
        cycle - over.x - 6.0,
        line.name.as_str(),
    );
    canvas.text_fitted(
        pt(cycle, y),
        style,
        until - cycle - 6.0,
        line.cycle.as_str(),
    );
    if let Some(day) = line.until {
        let words = if line.ink == Ink::Amber {
            format!("Expired {day}")
        } else {
            format!("Current until {day}")
        };
        canvas.text_fitted(pt(until, y), style, over.right() - until, &words);
    }
}

/// How far the line of a database stands from the ends of its key, which has a sign for the
/// choice at its left.
const CHOSEN: [f32; 2] = [38.0, 10.0];

pub(super) fn of_updates(page: &UpdatesView) -> Vec<Key> {
    let lines = page.lines.iter().enumerate();
    let offered = lines.filter(|(_, line)| line.is_some());
    offered
        .map(|(nth, _)| {
            let look = Look::Words(String::new(), false);
            Key::new(offer(page, nth), look, Touch::Choose(nth))
        })
        .collect()
}

fn offer(page: &UpdatesView, nth: usize) -> Rect {
    OFFERED.cell([1, page.lines.len()], [0, nth], 2.0)
}

pub(super) fn updates_title(canvas: &mut Canvas<'_>) {
    let style = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text(pt(274.0, 14.0), style, "Datacard Updates");
}

/// What stands on the keys of the databases.
pub(super) fn updates(canvas: &mut Canvas<'_>, page: &UpdatesView) {
    for (nth, line) in page.lines.iter().enumerate() {
        let Some(line) = line else { continue };
        let key = offer(page, nth);
        let [before, after] = CHOSEN;
        let room = Rect::new(key.x + before, key.y, key.w - before - after, key.h);
        database(canvas, room, &line.database);
        if line.is_chosen {
            check(canvas, pt(key.x + 19.0, key.centre().y));
        }
    }
}

/// The sign for what is chosen, or for what works.
pub(super) fn check(canvas: &mut Canvas<'_>, at: sim_glass::Point) {
    let sign = [
        pt(at.x - 7.0, at.y),
        pt(at.x - 2.0, at.y + 6.0),
        pt(at.x + 8.0, at.y - 7.0),
    ];
    canvas.path(&sign, 3.0, Theme::GREEN);
}

pub(super) fn of_self_test(page: &SelfTestView) -> Vec<Key> {
    fuel_keys(FUEL, [&page.on_board, &page.flow])
}

pub(super) fn of_capacities(page: &CapacitiesView) -> Vec<Key> {
    fuel_keys(CAPACITIES, [&page.full, &page.tabs])
}

fn fuel_keys(over: Rect, keys: [&FuelKey; 2]) -> Vec<Key> {
    let keys = keys.into_iter().enumerate();
    keys.map(|(nth, key)| {
        let (name, touch) = match key.field {
            FuelField::OnBoard => ("Fuel on Board", Touch::FuelOnBoard),
            FuelField::Flow => ("Fuel Flow", Touch::FuelFlow),
            FuelField::Full => ("Fuel Full Capacity", Touch::FullCapacity),
            FuelField::Tabs => ("Fuel Tab Capacity", Touch::TabCapacity),
        };
        let value = fuel(key.field, key.value, key.unit);
        let look = Look::Value(name.to_owned(), value);
        Key::new(over.cell([2, 1], [nth, 0], 24.0), look, touch).sized(PageCaps::LABEL)
    })
    .collect()
}

pub(super) fn self_test(canvas: &mut Canvas<'_>, page: &SelfTestView) {
    part(canvas, TEST, SelfTestView::TITLE);
    let [first, step] = ROW;
    for (nth, line) in page.lines.iter().enumerate() {
        let [name_x, value_x] = if nth < 4 { COLUMNS[0] } else { COLUMNS[1] };
        let y = first + step * (nth % 4) as f32;
        let (name, value) = match line {
            SelfTestLine::Word(name, word) => (*name, (*word).to_owned()),
            SelfTestLine::Degrees(name, direction) => (*name, degrees(*direction)),
        };
        let style = bold(PageCaps::LABEL, Theme::LABEL).left();
        canvas.text(pt(name_x, y), style, name);
        let value_style = style.coloured(Theme::WHITE);
        canvas.text_fitted(pt(value_x, y), value_style, 100.0, &value);
    }
}

pub(super) fn capacities(canvas: &mut Canvas<'_>) {
    canvas.rounded(WINDOW, 6.0, Some(Theme::BLACK), Some((2.0, Theme::EDGE)));
    let style = bold(PageCaps::TITLE, Theme::WHITE);
    let at = pt(WINDOW.centre().x, WINDOW.y + 24.0);
    canvas.text(at, style, CapacitiesView::TITLE);
}
