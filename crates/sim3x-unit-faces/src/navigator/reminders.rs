//! The messages that the crew writes for itself (sec. 14.8).

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{
    DraftView, NumberEntry, ReminderKey, ReminderKind, ReminderLine, ReminderList, ReminderMenu,
    ReminderTime, ReminderTouch, RemindersView, TimeOf, Touch, UtilitiesView, UtilityTouch,
    WhenTouch,
};

use super::entries::{self, EDGE, ROWS, frame, row, shown};
use super::keys::{Key, Look};
use super::measured::measured;
use super::pads;
use super::plan;
use super::settings::title;
use crate::faces::bold;

/// The middle of the line with the names of the columns, the key to write a message, and the
/// messages under it (fig. 14-49).
const HEADS: f32 = 37.0;
const CREATE: Rect = Rect::new(80.0, 48.0, 388.0, 42.0);
const LINES: Rect = Rect::new(80.0, 94.0, 388.0, 154.0);
/// How far apart they are.
pub(super) const LINE_PITCH: f32 = (LINES.h + entries::GAP) / 3.0;
/// The room for the time that is left at the end of a line, and what is left at either end.
const REMAINING: f32 = 104.0;
const MARGIN: f32 = 10.0;
/// The words of the message over the keys of its menu.
const NAMED: f32 = 40.0;
const MENU: Rect = Rect::new(80.0, 58.0, 388.0, 190.0);
/// The two keys of the page on which a message is written, the line under the second one, and the
/// frame with what that asks for (fig. 14-50).
const WORDS: Rect = Rect::new(82.0, 34.0, 256.0, 80.0);
const KIND: Rect = Rect::new(352.0, 34.0, 114.0, 80.0);
const FRAME: Rect = Rect::new(82.0, 128.0, 384.0, 114.0);
const TIMER: Rect = Rect::new(196.0, 150.0, 156.0, 70.0);
const MOMENT: Rect = Rect::new(94.0, 150.0, 360.0, 70.0);
/// What stands for words that nobody has written yet, for a time that is not known, and for a
/// day.
const NO_WORDS: &str = "__________";
const NO_TIME: &str = "__:__:__";
const NOTHING: &str = "______";

const fn touch(touch: ReminderTouch) -> Touch {
    Touch::Utility(UtilityTouch::Reminder(touch))
}

pub(super) fn keys(page: &RemindersView) -> Vec<Key> {
    match page {
        RemindersView::List(page) => of_list(page),
        RemindersView::Menu(page) => {
            let keys = page.keys.into_iter().enumerate();
            let key = |(nth, (key, works)): (usize, (ReminderKey, bool))| {
                let place = row(MENU, ReminderKey::ALL.len(), nth);
                Key::words(place, key.as_str(), touch(ReminderTouch::Key(key))).working(works)
            };
            keys.map(key).collect()
        }
        RemindersView::Asks(_) => {
            vec![Key::words(plan::ACCEPT, "OK", touch(ReminderTouch::Accept))]
        }
        RemindersView::Draft(page) => of_draft(page),
        RemindersView::Words(_, keys) => pads::of_words(keys),
        RemindersView::Kinds(chosen) => {
            let kinds = ReminderKind::ALL.iter().enumerate();
            let key = |(nth, kind): (usize, &ReminderKind)| {
                let look = Look::Words(kind.as_str().to_owned(), kind == chosen);
                let place = row(ROWS, ReminderKind::ALL.len(), nth);
                Key::new(place, look, touch(ReminderTouch::Choose(*kind)))
            };
            kinds.map(key).collect()
        }
        RemindersView::Timer(_) => pads::digits(),
    }
}

fn of_list(page: &ReminderList) -> Vec<Key> {
    let word = DraftView::CREATE;
    let create = Key::words(CREATE, word, touch(ReminderTouch::Create)).working(page.can_create);
    let lines = shown(&page.lines).map(|(nth, line)| {
        let place = row(LINES, page.lines.len(), nth);
        Key::new(place, Look::Bare, touch(ReminderTouch::Open(line.place)))
    });
    [create].into_iter().chain(lines).collect()
}

fn of_draft(page: &DraftView) -> Vec<Key> {
    let [words, kind, timer] = DraftView::NAMES;
    let written = if page.words.is_empty() {
        NO_WORDS
    } else {
        page.words.as_str()
    };
    let value = |name: &str, value: String| Look::Value(name.to_owned(), value);
    let mut keys = vec![
        Key::new(
            WORDS,
            value(words, written.to_owned()),
            touch(ReminderTouch::Words),
        ),
        Key::new(
            KIND,
            value(kind, page.kind.as_str().to_owned()),
            touch(ReminderTouch::Kind),
        ),
    ];
    match page.time {
        ReminderTime::Timer(time) => {
            let look = value(timer, time.to_string());
            keys.push(Key::new(TIMER, look, touch(ReminderTouch::Timer)));
        }
        ReminderTime::Moment(moment) => {
            let written = moment.map_or([NOTHING; 2].map(str::to_owned), |(day, time)| {
                [day.to_string(), time.to_string()]
            });
            let names = TimeOf::Reminder.names().into_iter().zip(written);
            let touches = [WhenTouch::Date, WhenTouch::Time];
            for (nth, ((name, written), does)) in names.zip(touches).enumerate() {
                let place = MOMENT.cell([2, 1], [nth, 0], 12.0);
                let does = Touch::Utility(UtilityTouch::When(does));
                let key = Key::new(place, value(name, written), does);
                keys.push(key.working(moment.is_some()));
            }
        }
    }
    keys
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &RemindersView) {
    let [words, kind, timer] = DraftView::NAMES;
    match page {
        RemindersView::List(page) => list(canvas, page),
        RemindersView::Menu(page) => {
            title(canvas, ReminderMenu::TITLE);
            let style = bold(PageCaps::ROW, Theme::WHITE);
            let at = pt(MENU.centre().x, NAMED);
            canvas.text_fitted(at, style, MENU.w, page.words.as_str());
        }
        RemindersView::Asks(words) => {
            plan::window(canvas, RemindersView::QUESTION, words.as_str());
        }
        RemindersView::Draft(page) => {
            title(canvas, page.title());
            let middle = KIND.centre().x;
            let ends = [KIND.bottom(), FRAME.y].map(|y| pt(middle, y));
            let [from, to] = ends;
            canvas.line(from, to, EDGE, Theme::RULE);
            canvas.rounded(FRAME, 8.0, None, Some((EDGE, Theme::RULE)));
        }
        RemindersView::Words(entry, keys) => pads::words(canvas, words, entry, keys),
        RemindersView::Kinds(_) => title(canvas, &format!("Select {kind}")),
        RemindersView::Timer(entry) => duration(canvas, timer, entry),
    }
}

fn list(canvas: &mut Canvas<'_>, page: &ReminderList) {
    let name = ReminderList::TITLE;
    title(canvas, &format!("{} - {name}", UtilitiesView::TITLE));
    let [words, remaining] = ReminderList::HEADS;
    let small = bold(PageCaps::LABEL, Theme::LABEL);
    let [left, right] = [LINES.x + MARGIN, LINES.right() - MARGIN];
    canvas.text(pt(left, HEADS), small.left(), words);
    canvas.text(pt(right, HEADS), small.right(), remaining);
    for (nth, line) in shown(&page.lines) {
        of_line(canvas, row(LINES, page.lines.len(), nth), &line);
    }
}

fn of_line(canvas: &mut Canvas<'_>, place: Rect, line: &ReminderLine) {
    frame(canvas, place);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let middle = place.centre().y;
    let room = place.w - REMAINING - 3.0 * MARGIN;
    let words = line.words.as_str();
    canvas.text_fitted(pt(place.x + MARGIN, middle), style.left(), room, words);
    let left = line.remaining;
    let left = left.map_or_else(|| NO_TIME.to_owned(), |left| left.to_string());
    let at = pt(place.right() - MARGIN, middle);
    measured(canvas, at, style.right(), REMAINING, &left);
}

/// The keypad for a time that goes by, whose number has the figures of the hours, the minutes and
/// the seconds in a row.
pub(super) fn duration(canvas: &mut Canvas<'_>, name: &str, number: &NumberEntry) {
    let written = number.value().map_or_else(
        || NO_TIME.to_owned(),
        |row| {
            let row = row as u32;
            let [hours, minutes, seconds] = [row / 10_000, row / 100 % 100, row % 100];
            format!("{hours:02}:{minutes:02}:{seconds:02}")
        },
    );
    pads::entry(canvas, name, &written, number.is_changed());
}
