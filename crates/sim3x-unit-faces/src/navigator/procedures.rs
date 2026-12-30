//! The pages with procedures, and what is asked over whatever page there is (sec. 6).

use sim_glass::{Align, Canvas, PageCaps, Point, Rect, Rgba8, Text, Theme, Ui, pt};
use sim3x_navigator::{
    ChannelView, FlyKey, ForRunway, LoadedProcedure, OptionKey, OptionsView, OverviewView,
    Procedure, ProcedureKind, ProcedureList, ProcedureListView, ProcedureRow, ProcedureTouch,
    ProceduresView, SelectionKey, SelectionView, Touch, Transition, WindowKey, WindowView,
};

use super::entered::Around;
use super::entries::{ROWS, row, shown};
use super::keys::{Key, Look};
use super::pads;
use super::settings::{TITLE, title};
use super::writing::in_lines;
use crate::faces::bold;

/// The three keys of the kinds, and beside them those that have an approach flown (fig. 6-2).
const KINDS: Rect = Rect::new(82.0, 34.0, 261.0, 209.0);
const FLOWN: Rect = Rect::new(355.0, 34.0, 104.0, 209.0);
/// The rows of the page on which a procedure is put together, and how wide the left one of two
/// keys in it is (fig. 6-18).
const SELECTION: Rect = Rect::new(82.0, 34.0, 377.0, 209.0);
const LEFT: f32 = 142.0;
/// The options of a procedure.
const OPTIONS: Rect = Rect::new(120.0, 34.0, 310.0, 209.0);
/// What stands on the page while something is asked, and its key.
const QUESTION: Rect = Rect::new(120.0, 30.0, 310.0, 190.0);
const ACCEPT: Rect = Rect::new(215.0, 144.0, 120.0, 60.0);
/// The window at the missed approach point (fig. 6-21), and its two keys.
const WINDOW: Rect = Rect::new(94.0, 10.0, 360.0, 232.0);
const ANSWERS: Rect = Rect::new(118.0, 156.0, 312.0, 74.0);
const GAP: f32 = 12.0;
/// What stands for something that was not chosen.
const EMPTY: &str = "________________";
/// The sign of an approach that satellites lead along, between its name and how well they do.
const BY_SATELLITES: &str = " GPS ";

pub(super) fn keys(page: &ProceduresView) -> Vec<Key> {
    match page {
        ProceduresView::Overview(page) => of_overview(page),
        ProceduresView::Selection(page) => of_selection(page),
        ProceduresView::List(page) => {
            let lines = shown(&page.lines);
            lines.map(|(nth, line)| of_line(nth, line)).collect()
        }
        ProceduresView::Channel(_) => pads::digits(),
        ProceduresView::Options(page) => of_options(page),
        ProceduresView::Removes(..) => vec![Key::words(ACCEPT, "OK", did(ProcedureTouch::Accept))],
    }
}

/// Draws what stands beneath the keys.
pub(super) fn draw(canvas: &mut Canvas<'_>, page: &ProceduresView) {
    match page {
        ProceduresView::Overview(_) => title(canvas, OverviewView::TITLE),
        ProceduresView::Selection(page) => {
            title(canvas, &format!("PROC - {}", page.kind.as_str()));
        }
        ProceduresView::List(page) => list_title(canvas, page),
        ProceduresView::Channel(page) => channel(canvas, page),
        ProceduresView::Options(page) => {
            title(canvas, &format!("{} Options", page.kind.as_str()));
        }
        ProceduresView::Removes(kind, loaded) => question(canvas, *kind, loaded.as_ref()),
    }
}

/// Draws the names of the procedures on their keys: a small sign in them is more than a key says
/// itself.
pub(super) fn over(canvas: &mut Canvas<'_>, page: &ProceduresView) {
    match page {
        ProceduresView::Overview(page) => {
            for (nth, (kind, loaded)) in page.kinds.iter().enumerate() {
                if let Some(loaded) = loaded {
                    in_plan(canvas, third(KINDS, nth), *kind, loaded);
                }
            }
        }
        ProceduresView::Selection(page) => {
            if let Some(chosen) = &page.chosen {
                let [_, value] =
                    Ui::<Touch>::name_and_value(place(page.kind, SelectionKey::Procedure));
                let words = Named::of(chosen);
                words.draw(canvas, value.centre(), value.w, Theme::CYAN);
            }
        }
        ProceduresView::List(page) => {
            for (nth, (line, _)) in shown(&page.lines) {
                if let ProcedureRow::Procedure(line) = line {
                    let mut place = row(ROWS, page.lines.len(), nth);
                    if matches!(page.list, ProcedureList::Every { .. }) {
                        let corner = pt(place.x + 8.0, place.y + 11.0);
                        let label = bold(PageCaps::SMALL, Theme::WHITE).left();
                        canvas.text(corner, label, line.kind.as_str());
                        [_, place] = Ui::<Touch>::name_and_value(place);
                    }
                    let words = Named::of(&line);
                    words.draw(canvas, place.centre(), place.w - 20.0, Theme::WHITE);
                }
            }
        }
        ProceduresView::Channel(_) | ProceduresView::Options(_) | ProceduresView::Removes(..) => {}
    }
}

/// The `nth` of three rows in `rooms`, as far apart as the keys of these pages are.
fn third(rooms: Rect, nth: usize) -> Rect {
    rooms.cell([1, 3], [0, nth], GAP)
}

const fn did(touch: ProcedureTouch) -> Touch {
    Touch::Procedures(touch)
}

/// What a procedure is called, with how well satellites lead along it.
struct Named {
    before: String,
    level: Option<String>,
}

impl Named {
    fn of(procedure: &Procedure) -> Self {
        Self {
            before: procedure.name.as_str().to_owned(),
            level: procedure.level.map(|level| level.as_str().to_owned()),
        }
    }

    /// Writes it round `at`, in letters that have `room`.
    fn draw(&self, canvas: &mut Canvas<'_>, at: Point, room: f32, colour: Rgba8) {
        let Some(level) = &self.level else {
            let style = bold(PageCaps::ROW, colour);
            return canvas.text_fitted(at, style, room, &self.before);
        };
        let runs = |size: f32| -> [(Text, &str); 3] {
            [
                (bold(size, colour), &self.before),
                (bold(size * 0.7, colour), BY_SATELLITES),
                (bold(size, colour), level),
            ]
        };
        let whole = runs(PageCaps::ROW);
        let wide: f32 = whole
            .map(|(style, words)| canvas.width(style, words))
            .iter()
            .sum();
        let size = PageCaps::ROW * (room / wide.max(room));
        canvas.runs(at, Align::Centre, &runs(size));
    }
}

fn of_overview(page: &OverviewView) -> Vec<Key> {
    let kinds = page.kinds.iter().enumerate();
    let kinds = kinds.map(|(nth, (kind, loaded))| {
        let (name, value) = match loaded {
            None => (kind.as_str(), EMPTY),
            Some(loaded) if loaded.level.is_none() => (kind.as_str(), ""),
            Some(_) => ("", ""),
        };
        let look = Look::Value(name.to_owned(), value.to_owned());
        Key::new(third(KINDS, nth), look, did(ProcedureTouch::Kind(*kind)))
    });
    let flown = page.keys.iter().enumerate();
    let flown = flown.map(|(nth, (key, works))| {
        let words = match key {
            FlyKey::Approach => "Activate\nApproach",
            FlyKey::Vectors => "Activate\nVectors\nTo Final",
            FlyKey::Missed => "Activate\nMissed\nApproach",
        };
        let touch = did(ProcedureTouch::Fly(*key));
        in_rows(third(FLOWN, nth), words, touch).working(*works)
    });
    kinds.chain(flown).collect()
}

/// A key with words in rows, of which it has room for three only in smaller letters.
fn in_rows(place: Rect, words: &str, touch: Touch) -> Key {
    let key = Key::words(place, words, touch);
    if words.lines().count() > 2 {
        key.sized(PageCaps::LABEL)
    } else {
        key
    }
}

/// What is in the plan stands with its airport, and how well satellites lead under it. Then the
/// name of the key is smaller, so that all three have room.
fn in_plan(canvas: &mut Canvas<'_>, key: Rect, kind: ProcedureKind, loaded: &LoadedProcedure) {
    let named = format!("{} {}", loaded.airport.as_str(), loaded.name.as_str());
    let (x, room) = (key.centre().x, key.w - 12.0);
    let style = bold(PageCaps::ROW, Theme::CYAN);
    let Some(level) = &loaded.level else {
        let [_, value] = Ui::<Touch>::name_and_value(key);
        return canvas.text_fitted(value.centre(), style, room, &named);
    };
    let first = Named {
        before: named,
        level: Some(String::new()),
    };
    let row = |part: f32| pt(x, key.y + key.h * part);
    let name = bold(PageCaps::LABEL, Theme::WHITE);
    canvas.text_fitted(row(0.18), name, room, kind.as_str());
    first.draw(canvas, row(0.48), room, Theme::CYAN);
    canvas.text_fitted(row(0.78), style, room, level.as_str());
}

/// What stands on the `key` over the legs of a procedure in the plan: one line if it has room for
/// that, and two otherwise (fig. 6-7, 6-14 and 6-22).
pub(super) fn over_legs(
    canvas: &mut Canvas<'_>,
    key: Rect,
    kind: ProcedureKind,
    loaded: &LoadedProcedure,
) {
    let (Point { x, y }, room) = (key.centre(), key.w - 12.0);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let first = format!("{} - {}", kind.as_str(), loaded.airport.as_str());
    let whole = format!("{first} {}", loaded.name.as_str());
    if loaded.level.is_none() && canvas.width(style, &whole) <= room {
        return canvas.text(pt(x, y), style, &whole);
    }
    let named = Named {
        before: loaded.name.as_str().to_owned(),
        level: loaded.level.map(|level| level.as_str().to_owned()),
    };
    canvas.text_fitted(pt(x, key.y + key.h * 0.29), style, room, &first);
    named.draw(canvas, pt(x, key.y + key.h * 0.71), room, Theme::WHITE);
}

/// What stands in the row over the points of a procedure in the picture of a plan (fig. 4-82).
pub(super) fn over_points(
    canvas: &mut Canvas<'_>,
    row: Rect,
    kind: ProcedureKind,
    loaded: &LoadedProcedure,
) {
    let (Point { x, y }, room) = (row.centre(), row.w - 12.0);
    let style = bold(PageCaps::SMALL, Theme::WHITE);
    let first = format!("{} - {}", kind.as_str(), loaded.airport.as_str());
    let level = loaded.level.as_ref();
    let level = level.map_or_else(String::new, |it| format!("{BY_SATELLITES}{}", it.as_str()));
    let second = format!("{}{level}", loaded.name.as_str());
    for (y, words) in [(y - 7.0, first), (y + 7.0, second)] {
        canvas.text_fitted(pt(x, y), style, room, &words);
    }
}

/// Writes round `at` what was chosen on the page where a procedure is put together, over the
/// picture of it: the runway, the transition and its name in the order in which they are flown
/// (fig. 6-6, 6-13 and 6-20).
pub(super) fn chosen(canvas: &mut Canvas<'_>, at: Point, room: f32, page: &SelectionView) {
    let (Some(airport), Some(chosen)) = (&page.airport, &page.chosen) else {
        return;
    };
    let transition = page.transition.as_ref();
    let transition = transition.filter(|it| **it != Transition::None);
    let transition = transition.map(Transition::as_str);
    let runway = page.runway.as_ref().map(ForRunway::as_str);
    let (airport, name) = (airport.as_str(), Named::of(chosen));
    let behind = transition.map_or_else(String::new, |it| format!(" - {it}"));
    let [first, last] = match page.kind {
        ProcedureKind::Departure => [runway, transition],
        ProcedureKind::Arrival => [transition, runway],
        ProcedureKind::Approach => {
            let before = format!("{airport} - {}", name.before);
            let named = match name.level {
                Some(level) => Named {
                    before,
                    level: Some(level + &behind),
                },
                None => Named {
                    before: before + &behind,
                    level: None,
                },
            };
            return named.draw(canvas, at, room, Theme::WHITE);
        }
    };
    let parts = [first, Some(name.before.as_str()), last];
    let parts: Vec<&str> = parts.into_iter().flatten().collect();
    let words = format!("{airport} {}", parts.join("."));
    canvas.text_fitted(at, bold(PageCaps::ROW, Theme::WHITE), room, &words);
}

/// Where a key of the page stands on which a procedure of `kind` is put together. What is flown
/// first stands before the other: of a departure the runway, and of an arrival the transition
/// (fig. 6-5 and 6-12).
fn place(kind: ProcedureKind, key: SelectionKey) -> Rect {
    let is_approach = kind == ProcedureKind::Approach;
    let half = |nth, column| {
        if !is_approach {
            return third(SELECTION, nth).cell([2, 1], [column, 0], GAP);
        }
        let (left, right) = third(SELECTION, nth).split_left(LEFT);
        if column == 0 {
            left
        } else {
            right.split_left(GAP).1
        }
    };
    let foot = |column| third(SELECTION, 2).cell([3, 1], [column, 0], GAP);
    match key {
        SelectionKey::Airport => half(0, 0),
        SelectionKey::Procedure => half(0, 1),
        SelectionKey::Transition => half(1, usize::from(kind == ProcedureKind::Departure)),
        SelectionKey::Runway => half(1, usize::from(kind == ProcedureKind::Arrival)),
        SelectionKey::Channel => half(1, 1),
        SelectionKey::Preview => foot(0),
        SelectionKey::Load => foot(1),
        SelectionKey::LoadAndActivate => foot(2),
    }
}

fn of_selection(page: &SelectionView) -> Vec<Key> {
    let keys = page.keys.iter().flatten();
    let key = |(key, works): &(SelectionKey, bool)| {
        let value = |name: &str, value: Option<&str>| {
            Look::Value(name.to_owned(), value.unwrap_or("______").to_owned())
        };
        let words = |words: &str| Look::Words(words.to_owned(), false);
        let look = match key {
            SelectionKey::Airport => value("Airport", page.airport.as_ref().map(|it| it.as_str())),
            SelectionKey::Procedure => value(page.kind.as_str(), page.chosen.map(|_| "")),
            SelectionKey::Transition => {
                value("Transition", page.transition.as_ref().map(|it| it.as_str()))
            }
            SelectionKey::Runway => value("Runway", page.runway.as_ref().map(|it| it.as_str())),
            SelectionKey::Channel => {
                let channel = page.chosen.and_then(|chosen| chosen.channel);
                let written = channel.map_or_else(
                    || "_____   _____".to_owned(),
                    |channel| format!("{:05}   {}", channel.number, channel.ident.as_str()),
                );
                value("Channel / ID", Some(&written))
            }
            SelectionKey::Preview => words("Preview"),
            SelectionKey::Load => words(&format!("Load\n{}", page.kind.as_str())),
            SelectionKey::LoadAndActivate => words("Load APPR\n& Activate"),
        };
        let touch = did(ProcedureTouch::Selection(*key));
        Key::new(place(page.kind, *key), look, touch).working(*works)
    };
    keys.map(key).collect()
}

/// The chosen one is lit. What a procedure is called is written over its key.
fn of_line(nth: usize, (line, is_chosen): (ProcedureRow, bool)) -> Key {
    let touch = did(ProcedureTouch::Choose(nth));
    let words = match line {
        ProcedureRow::Procedure(_) => String::new(),
        ProcedureRow::Transition(line) => line.as_str().to_owned(),
        ProcedureRow::Runway(line) => line.as_str().to_owned(),
    };
    Key::new(row(ROWS, 3, nth), Look::Words(words, is_chosen), touch)
}

/// What has the channel stands under the field, which is assumed.
fn channel(canvas: &mut Canvas<'_>, page: &ChannelView) {
    pads::entry(canvas, ChannelView::TITLE, &page.entry, Around::unit(""));
    let at = pads::BELOW;
    match &page.found {
        Some(found) => Named::of(found).draw(canvas, at, 300.0, Theme::WHITE),
        None if page.is_unknown => {
            let style = bold(PageCaps::LABEL, Theme::WHITE);
            canvas.text(at, style, ChannelView::NONE);
        }
        None => {}
    }
}

fn list_title(canvas: &mut Canvas<'_>, page: &ProcedureListView) {
    let words = match page.list {
        ProcedureList::Procedures { airport, kind } => {
            format!("Select {} - {}", kind.as_str(), airport.as_str())
        }
        ProcedureList::Every { airport } => format!("{} Procedures", airport.as_str()),
        ProcedureList::Channel { airport, number } => {
            format!("Select Approach - {} {number:05}", airport.as_str())
        }
        ProcedureList::Transitions { airport, .. } => {
            format!("Select Transition - {}", airport.as_str())
        }
        ProcedureList::Runways { airport, .. } => {
            format!("Select Runway - {}", airport.as_str())
        }
    };
    let words = match page.of.as_ref().map(Named::of) {
        Some(of) => Named {
            before: format!("{words} {}", of.before),
            ..of
        },
        None => Named {
            before: words,
            level: None,
        },
    };
    words.draw(canvas, TITLE, 380.0, Theme::WHITE);
}

/// The keys stand as in fig. 6-22.
fn of_options(page: &OptionsView) -> Vec<Key> {
    let short = match page.kind {
        ProcedureKind::Departure => "DEP",
        ProcedureKind::Arrival => "ARR",
        ProcedureKind::Approach => "APPR",
    };
    let keys = page.keys.iter().flatten();
    let key = |(key, works): &(OptionKey, bool)| {
        let half = |column, row| OPTIONS.cell([2, 3], [column, row], GAP);
        let touch = did(ProcedureTouch::Option(*key));
        let key = match key {
            OptionKey::Fly(FlyKey::Approach) => {
                Key::words(third(OPTIONS, 0), FlyKey::Approach.as_str(), touch)
            }
            OptionKey::Fly(FlyKey::Vectors) => {
                in_rows(half(0, 1), "Activate\nVectors\nto Final", touch)
            }
            OptionKey::Fly(FlyKey::Missed) => in_rows(half(1, 1), "Activate\nMissed\nAPPR", touch),
            OptionKey::Select => Key::words(half(0, 2), format!("Select\n{short}"), touch),
            OptionKey::Remove => Key::words(half(1, 2), format!("Remove\n{short}"), touch),
        };
        key.working(*works)
    };
    keys.map(key).collect()
}

fn question(canvas: &mut Canvas<'_>, kind: ProcedureKind, loaded: Option<&LoadedProcedure>) {
    let edge = Some((2.0, Theme::EDGE));
    canvas.rounded(QUESTION, 6.0, Some(Theme::WINDOW), edge);
    let middle = QUESTION.centre().x;
    let style = bold(PageCaps::TITLE, Theme::WHITE);
    let words = format!("Remove {}?", kind.as_str());
    canvas.text_fitted(
        pt(middle, QUESTION.y + 24.0),
        style,
        QUESTION.w - 20.0,
        &words,
    );
    if let Some(loaded) = loaded {
        let named = format!("{} {}", loaded.airport.as_str(), loaded.name.as_str());
        let at = pt(middle, QUESTION.y + 70.0);
        canvas.text_fitted(at, style, QUESTION.w - 20.0, &named);
    }
}

pub(super) fn of_window(page: &WindowView) -> Vec<Key> {
    let keys = page.keys().into_iter().enumerate();
    let key = |(nth, key): (usize, WindowKey)| {
        let place = ANSWERS.cell([2, 1], [nth, 0], 2.0 * GAP);
        let words = match key {
            WindowKey::Remain => in_lines(key.as_str()),
            // The keys of one window have their words in the same lines, however long they are.
            WindowKey::FlyHold | WindowKey::SkipHold => key.as_str().replace(' ', "\n"),
            WindowKey::Missed => key.as_str().replacen(" Missed ", "\nMissed\n", 1),
        };
        in_rows(place, &words, Touch::Window(key))
    };
    keys.map(key).collect()
}

/// It stands over whatever page there is.
pub(super) fn window(canvas: &mut Canvas<'_>, page: &WindowView) {
    let edge = Some((2.0, Theme::EDGE));
    canvas.rounded(WINDOW, 6.0, Some(Theme::BLACK), edge);
    let lines = [
        (page.title(), PageCaps::TITLE, 30.0),
        (page.text(), PageCaps::ROW, 92.0),
    ];
    for (words, size, y) in lines {
        let style = bold(size, Theme::WHITE);
        for (nth, line) in words.into_iter().enumerate() {
            let y = WINDOW.y + y + 1.5 * size * nth as f32;
            canvas.text_fitted(pt(WINDOW.centre().x, y), style, WINDOW.w - 20.0, line);
        }
    }
    for key in of_window(page) {
        key.draw(canvas);
    }
}
