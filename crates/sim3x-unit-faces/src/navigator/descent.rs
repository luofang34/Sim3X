//! The vertical calculator (sec. 14.1).

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{
    DescentNumber, DescentShown, DescentStatus, DescentTouch, DescentView, NumberEntry, Touch,
    UtilitiesView, UtilityTouch,
};

use super::direct::of_plan;
use super::entries::{ROWS, row, shown};
use super::keys::{Key, Look};
use super::measured::measured;
use super::pads;
use super::settings::title;
use super::writing::{DASHES, Writing, duration, in_lines};
use crate::faces::bold;

/// The keys in two rows and three columns, and the line over what is worked out (fig. 14-5).
const GRID: Rect = Rect::new(80.0, 28.0, 388.0, 142.0);
const GAP: f32 = 8.0;
const RULE: [f32; 3] = [102.0, 446.0, 180.0];
/// How low the names of what is worked out stand, and the values under them.
const NAMES: f32 = 196.0;
const VALUES: f32 = 224.0;
/// The two keys of the menu, where that of the page with the guidance has its own. No figure has
/// this one.
const MENU: Rect = Rect::new(120.0, 80.0, 308.0, 76.0);

const fn touch(touch: DescentTouch) -> Touch {
    Touch::Utility(UtilityTouch::Descent(touch))
}

fn cell(column: usize, row: usize) -> Rect {
    GRID.cell([3, 2], [column, row], GAP)
}

pub(super) fn keys(page: &DescentView, writing: &Writing) -> Vec<Key> {
    match page {
        DescentView::Shown(page) => of_page(page, writing),
        DescentView::Menu(has_messages) => {
            let [restore, messages] = DescentView::KEYS;
            let key = |nth| MENU.cell([2, 1], [nth, 0], 16.0);
            let look = Look::Switch(in_lines(messages), *has_messages);
            vec![
                Key::words(key(0), in_lines(restore), touch(DescentTouch::Restore)),
                Key::new(key(1), look, touch(DescentTouch::Messages)),
            ]
        }
        DescentView::Number(number, entry, _) => {
            let mut keys = pads::digits();
            if number.has_sides() {
                keys.push(pads::round(pads::upper(0), "+/-", Touch::OtherSide));
            }
            if entry.has_point() {
                keys.push(pads::point());
            }
            keys
        }
        DescentView::Targets(lines) => {
            let line = |nth| {
                Key::new(
                    row(ROWS, lines.len(), nth),
                    Look::Bare,
                    touch(DescentTouch::Line(nth)),
                )
            };
            let lines = shown(lines);
            lines
                .map(|(nth, shown)| line(nth).working(shown.works))
                .collect()
        }
    }
}

fn of_page(page: &DescentShown, writing: &Writing) -> Vec<Key> {
    let value = |place, name: &str, value: String, does| {
        Key::new(place, Look::Value(name.to_owned(), value), touch(does))
    };
    let places = [cell(0, 0), cell(2, 0), cell(0, 1)];
    let numbers = places.into_iter().zip(DescentShown::NUMBERS);
    let numbers = numbers
        .zip(page.numbers)
        .map(|((place, (number, name)), shown)| {
            let written = writing.of_descent(number, shown, false);
            value(place, name, written, DescentTouch::Number(number))
        });
    let mut keys: Vec<Key> = numbers.collect();
    let [reference, target] = DescentShown::NAMES;
    let from = page.reference.as_str().to_owned();
    let from = value(cell(1, 0), reference, from, DescentTouch::Reference);
    keys.push(from.working(page.has_references));
    if page.has_sides {
        let side = Look::Choice(page.side.as_str());
        keys.push(Key::new(cell(1, 1), side, touch(DescentTouch::Side)));
    }
    let target = target.to_owned();
    let to = match page.target {
        Some(waypoint) => Look::Waypoint(target, waypoint),
        None => Look::Value(target, DASHES.to_owned()),
    };
    let to = Key::new(cell(2, 1), to, touch(DescentTouch::Target));
    keys.push(to.working(page.has_targets));
    keys
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &DescentView, writing: &Writing) {
    match page {
        DescentView::Shown(page) => {
            let name = DescentView::title();
            title(canvas, &format!("{} - {name}", UtilitiesView::TITLE));
            results(canvas, page, writing);
        }
        DescentView::Menu(_) => title(canvas, &format!("{} Menu", DescentView::title())),
        DescentView::Number(number, entry, is_minus) => {
            keypad(canvas, *number, entry, *is_minus, writing);
        }
        DescentView::Targets(lines) => {
            title(canvas, DescentView::TARGETS);
            for (nth, line) in shown(lines) {
                of_plan(canvas, row(ROWS, lines.len(), nth), &line);
            }
        }
    }
}

fn results(canvas: &mut Canvas<'_>, page: &DescentShown, writing: &Writing) {
    let white = |size| bold(size, Theme::WHITE);
    if !page.has_sides {
        // The last waypoint leaves no choice (sec. 14.1.5).
        let place = cell(1, 1);
        let side = page.side.as_str();
        canvas.text_fitted(place.centre(), white(PageCaps::ROW), place.w, side);
    }
    let [from, to, y] = RULE;
    canvas.line(pt(from, y), pt(to, y), 1.0, Theme::RULE);
    let status = match page.status {
        DescentStatus::Unknown => DASHES.to_owned(),
        DescentStatus::Ahead(time) => format!("{} {}", page.status.words(), duration(Some(time))),
        status => status.words().to_owned(),
    };
    let [left, right] = [GRID.x, GRID.right()];
    let [status_name, required] = DescentShown::RESULTS;
    let small = white(PageCaps::LABEL);
    let large = white(PageCaps::VALUE);
    canvas.text(pt(left, NAMES), small.left(), status_name);
    canvas.text(pt(right, NAMES), small.right(), required);
    canvas.text_fitted(pt(left, VALUES), large.left(), 270.0, &status);
    let speed = writing.rate_or_dashes(page.required_fpm);
    measured(canvas, pt(right, VALUES), large.right(), 110.0, &speed);
}

/// The keypad for a number (fig. 14-6 to 14-8).
fn keypad(
    canvas: &mut Canvas<'_>,
    number: DescentNumber,
    entry: &NumberEntry,
    is_minus: bool,
    writing: &Writing,
) {
    let value = entry.value();
    let value = value.map_or_else(
        || DASHES.to_owned(),
        |value| writing.of_descent(number, value, is_minus),
    );
    pads::entry(canvas, number.as_str(), &value, entry.is_changed());
}
