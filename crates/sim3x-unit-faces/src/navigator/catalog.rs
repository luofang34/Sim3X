//! The pages with the plans in memory (sec. 4.3.7 and 4.3.8).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    CatalogKey, CatalogLine, CatalogListView, CatalogQuestion, CatalogRow, CatalogTouch,
    CatalogView, PlanTouch, RouteKey, RouteOptionsView, Touch,
};

use super::entries::{row, shown};
use super::keys::Key;
use super::plan::{ACCEPT, heading, window};
use super::signs::{bare, body, waypoint};
use super::writing::in_lines;
use crate::faces::bold;

/// The title of the list, how full the memory is, and the names of the two columns under them
/// (fig. 4-56).
const TITLE: Point = pt(84.0, 12.0);
const ROOM: Point = pt(464.0, 12.0);
const NAMES: f32 = 31.0;
pub(super) const LIST: Rect = Rect::new(80.0, 40.0, 388.0, 208.0);
/// The options of a plan in two columns (fig. 4-57), and the keys of the menu side by side
/// (fig. 4-68).
const OPTIONS: Rect = Rect::new(146.0, 28.0, 256.0, 218.0);
const MENU: Rect = Rect::new(92.0, 92.0, 364.0, 90.0);

const fn touch(touch: CatalogTouch) -> Touch {
    Touch::Plan(PlanTouch::Catalog(touch))
}

fn line(nth: usize) -> Rect {
    row(LIST, 3, nth)
}

/// The halves of a line: where the plan begins, and where it ends.
fn halves(line: Rect) -> [Rect; 2] {
    let (left, right) = line.split_left(line.w / 2.0);
    [left, right]
}

pub(super) fn keys(page: &CatalogView) -> Vec<Key> {
    match page {
        CatalogView::List(page) => shown(&page.lines).map(of_line).collect(),
        CatalogView::Options(page) => {
            let keys = page.keys.iter().enumerate();
            keys.map(|(nth, (key, works))| of_route(nth, *key).working(*works))
                .collect()
        }
        CatalogView::Menu(keys) => {
            let keys = keys.iter().enumerate();
            keys.map(|(nth, (key, works))| of_menu(nth, *key).working(*works))
                .collect()
        }
        CatalogView::Asks(_) => vec![Key::words(ACCEPT, "OK", touch(CatalogTouch::Accept))],
    }
}

fn of_line((nth, shown): (usize, CatalogLine)) -> Key {
    match shown {
        CatalogLine::Plan(_) => bare(line(nth), PlanTouch::Catalog(CatalogTouch::Plan(nth))),
        CatalogLine::Create(works) => {
            Key::words(line(nth), CatalogLine::CREATE, touch(CatalogTouch::Create)).working(works)
        }
    }
}

fn of_route(nth: usize, key: RouteKey) -> Key {
    let place = OPTIONS.cell([2, 3], [nth % 2, nth / 2], 8.0);
    let words = match key {
        RouteKey::Invert => "Invert &\nActivate".to_owned(),
        _ => key.as_str().to_owned(),
    };
    Key::words(place, words, touch(CatalogTouch::Route(key)))
}

fn of_menu(nth: usize, key: CatalogKey) -> Key {
    let place = MENU.cell([3, 1], [nth, 0], 18.0);
    Key::words(place, in_lines(key.as_str()), touch(CatalogTouch::Key(key)))
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &CatalogView) {
    match page {
        CatalogView::List(page) => list(canvas, page),
        CatalogView::Options(page) => {
            let name = page.plan.name;
            let words = format!("{} - {}", name.as_str(), RouteOptionsView::TITLE);
            heading(canvas, &words);
        }
        CatalogView::Menu(_) => heading(canvas, CatalogView::MENU),
        CatalogView::Asks(question) => ask(canvas, question),
    }
}

fn list(canvas: &mut Canvas<'_>, page: &CatalogListView) {
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    canvas.text_fitted(TITLE, style, 210.0, CatalogView::TITLE);
    let small = bold(PageCaps::SMALL, Theme::LABEL);
    let room = format!("Used: {}  Empty: {}", page.used, page.empty);
    canvas.text_fitted(ROOM, small.right(), 160.0, &room);
    for (half, name) in halves(LIST).into_iter().zip(CatalogListView::COLUMNS) {
        canvas.text(pt(half.x + 10.0, NAMES), small.left(), name);
    }
    for (nth, shown) in shown(&page.lines) {
        if let CatalogLine::Plan(row) = shown {
            plan(canvas, line(nth), &row);
        }
    }
}

/// A plan on its key: its ends, and its name below the first (fig. 4-63).
fn plan(canvas: &mut Canvas<'_>, key: Rect, row: &CatalogRow) {
    body(canvas, key);
    let [left, right] = halves(key);
    let names = [row.plan.name.as_str(), ""];
    for ((half, end), name) in [left, right].into_iter().zip(row.ends).zip(names) {
        let ident = end.as_ref().map_or("", |end| end.ident.as_str());
        let kind = end.map(|end| end.kind);
        waypoint(canvas, half, [ident, name], kind, [Theme::WHITE; 2]);
    }
    let foot = key.y + key.h * 0.58;
    canvas.line(
        pt(right.x, key.y + 8.0),
        pt(right.x, foot),
        1.0,
        Theme::RULE,
    );
}

fn ask(canvas: &mut Canvas<'_>, question: &CatalogQuestion) {
    let words = question.words();
    match question.plan() {
        Some(plan) => window(canvas, words, &format!("{}?", plan.name.as_str())),
        None => window(canvas, words, ""),
    }
}
