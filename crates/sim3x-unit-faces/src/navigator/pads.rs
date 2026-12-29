//! The pages with a keypad (sec. 1.6.3, 2.2 and 16.4) and the keyboard for a name (sec. 2.4.4).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    AlongTrack, Amount, AmountView, DialView, FuelField, KeySet, NameEntry, NumberEntry,
    NumberView, PlanNumber, PlanTouch, Touch,
};

use super::hold;
use super::keys::{Key, Look, Way};
use super::measured::measured;
use super::writing::{Writing, fuel};
use crate::faces::bold;

/// The columns and the rows of the figures, and how large their keys are.
const COLUMNS: [f32; 5] = [118.0, 197.0, 277.0, 357.0, 436.0];
const ROWS: [f32; 2] = [124.0, 206.0];
const ROUND: f32 = 74.0;
const DIGITS: [[u8; 5]; 2] = [[1, 2, 3, 4, 5], [6, 7, 8, 9, 0]];
/// The row over them: the keys at the left, and the one that takes a sign back.
const UPPER: f32 = 42.0;
const FIRST: Rect = Rect::new(81.0, 10.0, 66.0, 62.0);
const SECOND: Rect = Rect::new(155.0, 10.0, 66.0, 62.0);
/// The one key in their place that has a value (fig. 4-16).
const WIDE: Rect = Rect::new(81.0, 10.0, 92.0, 62.0);
const ERASE: Rect = Rect::new(402.0, 10.0, 66.0, 62.0);
/// The title and the field with what is entered.
const TITLE: Point = pt(317.0, 16.0);
const ENTRY: Rect = Rect::new(236.0, 30.0, 160.0, 42.0);
/// Under that field, over the figures.
pub(super) const BELOW: Point = pt(317.0, 80.0);
/// The question whether a frequency is meant, with its two answers. The place is assumed.
const QUESTION: Rect = Rect::new(102.0, 100.0, 350.0, 130.0);
const ANSWERS: [Rect; 2] = [
    Rect::new(132.0, 156.0, 130.0, 58.0),
    Rect::new(292.0, 156.0, 130.0, 58.0),
];

/// The field for a name, its label and the row under the letters.
const NAME: Rect = Rect::new(78.0, 10.0, 312.0, 36.0);
const NAME_LABEL: Point = pt(84.0, 60.0);
const LETTERS: Rect = Rect::new(78.0, 78.0, 390.0, 124.0);
const FOOT: Rect = Rect::new(78.0, 206.0, 390.0, 42.0);
/// The widest that the key of a letter is.
const LETTER: f32 = 66.0;

fn at(centre: Point) -> Rect {
    Rect::centred(centre, ROUND, ROUND)
}

pub(super) fn round(centre: Point, word: &str, touch: Touch) -> Key {
    Key::new(at(centre), Look::Round(word.to_owned()), touch)
}

pub(super) fn digits() -> Vec<Key> {
    let rows = DIGITS.into_iter().zip(ROWS);
    let keys = rows.flat_map(|(digits, y)| {
        let row = digits.into_iter().zip(COLUMNS);
        row.map(move |(digit, x)| {
            round(pt(x, y), &digit.to_string(), Touch::Digit(digit)).sized(PageCaps::KEY)
        })
    });
    keys.chain([Key::words(ERASE, "BKSP", Touch::Erase)])
        .collect()
}

pub(super) const fn upper(column: usize) -> Point {
    let x = match column {
        0 => COLUMNS[0],
        _ => COLUMNS[1],
    };
    pt(x, UPPER)
}

pub(super) fn point() -> Key {
    round(upper(0), ".", Touch::Point).sized(PageCaps::KEY)
}

pub(super) fn of_number(page: &NumberView) -> Vec<Key> {
    let mut keys = digits();
    if page.has_capacities {
        keys.push(round(upper(0), "Full", Touch::Full));
        keys.push(round(upper(1), "Tabs", Touch::Tabs));
    }
    if page.has_point {
        keys.push(point());
    }
    keys
}

pub(super) fn number(canvas: &mut Canvas<'_>, page: &NumberView) {
    let title = match page.field {
        FuelField::OnBoard => "Fuel on Board",
        FuelField::Flow => "Fuel Flow",
        FuelField::Full => "Full Fuel Capacity",
        FuelField::Tabs => "Tab Fuel Capacity",
    };
    let value = fuel(page.field, page.entry.value(), page.unit);
    entry(canvas, title, &value, page.entry.is_changed());
}

pub(super) fn of_amount(page: &AmountView) -> Vec<Key> {
    let mut keys = digits();
    if let Some(is_minus) = page.is_minus {
        // The key names the side it leads to.
        let words = match (page.amount, is_minus) {
            (Amount::Variation, true) => "\u{b0}E",
            (Amount::Variation, false) => "\u{b0}W",
            (_, true) => "+",
            (_, false) => "-",
        };
        keys.push(Key::words(FIRST, words, Touch::OtherSide).sized(PageCaps::VALUE));
    }
    if page.amount.has_point() {
        keys.push(point());
    }
    keys
}

pub(super) fn amount(canvas: &mut Canvas<'_>, page: &AmountView, writing: &Writing) {
    let title = match page.amount {
        Amount::LocalOffset => "Local Offset",
        Amount::RunwayLength => "Runway Length",
        Amount::Proximity => "Proximity",
        Amount::AltitudeBuffer => "Altitude Buffer",
        Amount::Variation => "Magnetic Variation",
    };
    let is_minus = page.is_minus == Some(true);
    let value = writing.amount(page.amount, page.entry.value(), is_minus);
    entry(canvas, title, &value, page.entry.is_changed());
}

pub(super) fn of_frequency(page: &DialView) -> Vec<Key> {
    if page.asks {
        let [yes, no] = ANSWERS;
        return vec![
            Key::words(yes, "Yes", Touch::Confirm),
            Key::words(no, "No", Touch::Decline),
        ];
    }
    let mut keys = digits();
    if page.has_transfer {
        let has_one = page.entry.frequency().is_some();
        keys.push(Key::words(FIRST, "XFER", Touch::Transfer).working(has_one));
    }
    if let Some(is_on) = page.monitor {
        let look = Look::Switch("MON".to_owned(), is_on);
        keys.push(Key::new(SECOND, look, Touch::Monitor));
    }
    keys
}

pub(super) fn frequency(canvas: &mut Canvas<'_>, page: &DialView, writing: &Writing) {
    let value = writing.frequency_or_dashes(page.entry.side(), page.entry.frequency());
    entry(canvas, page.title(), &value, page.entry.is_changed());
    if page.asks {
        let edge = Some((2.0, Theme::EDGE));
        canvas.rounded(QUESTION, 6.0, Some(Theme::WINDOW), edge);
        let style = bold(PageCaps::ROW, Theme::WHITE);
        let at = pt(QUESTION.centre().x, QUESTION.y + 28.0);
        canvas.text_fitted(at, style, QUESTION.w - 20.0, DialView::QUESTION);
    }
}

/// The keypad for a course (fig. 5-2).
pub(super) fn course(canvas: &mut Canvas<'_>, title: &str, number: &NumberEntry) {
    let value = number.value();
    let value = value.map_or_else(|| "___\u{b0}".to_owned(), |deg| format!("{deg:03.0}\u{b0}"));
    entry(canvas, title, &value, number.is_changed());
}

/// The keys of the keypad for `number` on a page with the plan.
pub(super) fn keys_of_plan(number: PlanNumber) -> Vec<Key> {
    let mut keys = digits();
    if let PlanNumber::AlongTrack(along) = number {
        let look = Look::Value(AlongTrack::MODE.to_owned(), along.mode().to_owned());
        keys.push(Key::new(WIDE, look, Touch::Plan(PlanTouch::Mode)));
    }
    if number.has_point() {
        keys.push(point());
    }
    keys
}

/// The keypad for a number on a page with the plan.
pub(super) fn of_plan(canvas: &mut Canvas<'_>, number: PlanNumber, entered: &NumberEntry) {
    let title = number.as_str();
    match number {
        PlanNumber::Course => course(canvas, title, entered),
        PlanNumber::Offset => {
            let miles = entered.value();
            let value = miles.map_or_else(|| "__ NM".to_owned(), |miles| format!("{miles:.0} NM"));
            entry(canvas, title, &value, entered.is_changed());
        }
        PlanNumber::Hold(_, number) => {
            let value = hold::value_of(number, entered.value());
            entry(canvas, title, &value, entered.is_changed());
        }
        PlanNumber::AlongTrack(along) => {
            let sign = if along.is_before { '-' } else { '+' };
            let miles = entered.value();
            let miles = miles.map_or_else(|| "___".to_owned(), |miles| format!("{miles:03.0}"));
            let value = format!("{sign}{miles} NM");
            entry(canvas, title, &value, entered.is_changed());
        }
    }
}

/// The title and the field under it. What nobody has changed yet is highlighted as a whole.
pub(super) fn entry(canvas: &mut Canvas<'_>, title: &str, value: &str, is_changed: bool) {
    let style = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(TITLE, style, ENTRY.w, title);
    field(canvas, ENTRY, value, is_changed);
}

fn field(canvas: &mut Canvas<'_>, place: Rect, value: &str, is_changed: bool) {
    canvas.fill(place, Theme::RULE);
    let within = place.inset(4.0);
    let ink = if is_changed {
        Theme::CYAN
    } else {
        canvas.fill(within, Theme::CYAN);
        Theme::BLACK
    };
    let style = bold(PageCaps::VALUE, ink);
    measured(canvas, within.centre(), style, within.w - 8.0, value);
}

/// The keyboard with the blank.
pub(super) fn of_words(set: &KeySet) -> Vec<Key> {
    let mut keys = vec![Key::words(ERASE, "BKSP", Touch::Erase)];
    keys.extend(letters(set));
    let [_, _, blank, _] = foot(true);
    keys.push(Key::words(blank, "Space", Touch::Sign(' ')));
    keys.extend(sweeps());
    keys
}

/// The keyboard without the blank, which an identifier has not.
pub(super) fn of_identifier(keys: &KeySet) -> Vec<Key> {
    letters(keys).into_iter().chain(sweeps()).collect()
}

/// The letters, row by row as the keyboards of the figures have them.
fn letters(set: &KeySet) -> Vec<Key> {
    let signs = set.keys;
    let rows: &[usize] = match signs.len() {
        26 => &[10, 9, 7],
        13 => &[7, 6],
        10 => &[5, 5],
        _ => &[5],
    };
    let mut signs = signs.chars();
    let mut keys = Vec::new();
    for (row, count) in rows.iter().enumerate() {
        let room = LETTERS.cell([1, rows.len()], [0, row], 3.0);
        let wide = (LETTERS.w / *count as f32).min(LETTER);
        let from = room.centre().x - wide * *count as f32 / 2.0;
        for (column, sign) in signs.by_ref().take(*count).enumerate() {
            let x = from + wide * column as f32;
            let place = Rect::new(x + 1.5, room.y, wide - 3.0, room.h);
            keys.push(Key::words(place, sign, Touch::Sign(sign)).sized(PageCaps::VALUE));
        }
    }
    keys
}

fn sweeps() -> [Key; 2] {
    let [back, .., on] = foot(true);
    let sweep = |place, way, by| Key::new(place, Look::Arrow(way, ""), Touch::Sweep(by));
    [sweep(back, Way::Left, -1), sweep(on, Way::Right, 1)]
}

/// What stands in the row under the letters: a sweep back, the name of the set, the blank if it
/// `has_blank`, and a sweep on. The figures sweep with a finger over the letters; the two arrows
/// are ours.
fn foot(has_blank: bool) -> [Rect; 4] {
    const ARROW: f32 = 50.0;
    const BLANK: f32 = 64.0;
    const GAP: f32 = 4.0;
    let Rect { y, h, .. } = FOOT;
    let on = Rect::new(FOOT.right() - ARROW, y, ARROW, h);
    let blank = Rect::new(on.x - GAP - BLANK, y, BLANK, h);
    let back = Rect::new(FOOT.x, y, ARROW, h);
    let from = back.right() + GAP;
    let to = if has_blank { blank.x } else { on.x } - GAP;
    [back, Rect::new(from, y, to - from, h), blank, on]
}

/// The words that are being entered, what they are called, and the name of the set of keys.
pub(super) fn words<const N: usize>(
    canvas: &mut Canvas<'_>,
    name: &str,
    entry: &NameEntry<N>,
    keys: &KeySet,
) {
    field(canvas, NAME, entry.text().as_str(), entry.is_changed());
    let label = bold(PageCaps::LABEL, Theme::WHITE).left();
    canvas.text(NAME_LABEL, label, name);
    slider(canvas, keys, true);
}

/// The name of the set of keys between the two arrows.
pub(super) fn slider(canvas: &mut Canvas<'_>, keys: &KeySet, has_blank: bool) {
    let [_, set, ..] = foot(has_blank);
    canvas.rounded(set, 5.0, Some(Theme::BLACK), Some((1.5, Theme::EDGE)));
    let Some(first) = keys.name.find(keys.keys) else {
        let style = bold(PageCaps::ROW, Theme::WHITE);
        return canvas.text(set.centre(), style, keys.name);
    };
    // The slider shows all of its signs, and which of them are in view.
    let count = keys.name.chars().count() as f32;
    let cell = (set.w - 10.0) / count;
    let from = set.x + 5.0 + cell * first as f32;
    let in_view = cell * keys.keys.chars().count() as f32;
    canvas.fill(
        Rect::new(from, set.y + 3.0, in_view, set.h - 6.0),
        Theme::LIT_BOTTOM,
    );
    let style = bold(PageCaps::FINE, Theme::WHITE).in_cells(cell);
    canvas.text(set.centre(), style, keys.name);
}
