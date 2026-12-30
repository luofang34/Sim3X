//! The pages with a list: messages, frequencies, stations and the values of a setting (sec. 2.4,
//! 16.6 and 18).

use sim_glass::{Canvas, PageCaps, Point, Rect, Text, Theme, polar, pt};
use sim3x_lines::{Direction, Miles};
use sim3x_navigator::{
    Angle, ChoiceView, DetailsView, EntryLine, FieldTab, FindView, Frequency, Message, MessageLine,
    MessagesView, NearestFrequenciesView, OwnView, OwnsView, PlanView, RecentView, Setting, Side,
    StationView, Touch,
};

use super::keys::{Key, Look};
use super::measured::measured;
use super::settings::title as title_in_the_middle;
use super::writing::{Writing, angle, in_lines};
use crate::faces::bold;

/// Where the title of a list begins that is a page. One that opens over a page has its title in the
/// middle (fig. 3-9 and 3-10).
pub(super) const TITLE: Point = pt(84.0, 14.0);
/// The three rows of a list.
pub(super) const ROWS: Rect = Rect::new(80.0, 28.0, 388.0, 220.0);
/// The first row of the crew's own frequencies, and the three under it.
const ADD: Rect = Rect::new(80.0, 28.0, 388.0, 46.0);
pub(super) const OWN: Rect = Rect::new(80.0, 78.0, 388.0, 170.0);
/// The four keys of the ways to find a frequency.
const FIND: Rect = Rect::new(110.0, 58.0, 330.0, 156.0);
/// The values of a setting, and those of the field under the keys for its three lists.
pub(super) const VALUES: Rect = Rect::new(98.0, 28.0, 350.0, 220.0);
const TABS: Rect = Rect::new(98.0, 27.0, 350.0, 32.0);
const UNDER_TABS: Rect = Rect::new(98.0, 63.0, 350.0, 185.0);
/// What is left between two rows.
pub(super) const GAP: f32 = 4.0;
/// How wide the key at the end of a row is.
const KEY: f32 = 112.0;
pub(super) const EDGE: f32 = 1.5;
/// The middle of a page, for a word that stands alone on it.
const MIDDLE: Point = pt(274.0, 140.0);

pub(super) fn row(rows: Rect, count: usize, nth: usize) -> Rect {
    rows.cell([1, count], [0, nth], GAP)
}

/// The key at the end of `row`, and the room before it.
pub(super) fn parts(row: Rect) -> [Rect; 2] {
    let inside = row.inset(3.0);
    let (room, key) = inside.split_left(inside.w - KEY);
    let (room, _) = room.split_left(room.w - 3.0);
    [room, key]
}

pub(super) fn title(canvas: &mut Canvas<'_>, words: &str) {
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    canvas.text_fitted(TITLE, style, 380.0, words);
}

/// The line over `part`.
pub(super) fn rule(canvas: &mut Canvas<'_>, part: Rect) {
    let ends = [pt(part.x, part.y), pt(part.right(), part.y)];
    canvas.path(&ends, EDGE, Theme::RULE);
}

pub(super) fn frame(canvas: &mut Canvas<'_>, row: Rect) {
    canvas.rounded(row, 5.0, Some(Theme::BLACK), Some((EDGE, Theme::RULE)));
}

/// `lines` with the place of each in the list that is shown.
pub(super) fn shown<T: Copy, const N: usize>(
    lines: &[Option<T>; N],
) -> impl Iterator<Item = (usize, T)> {
    let lines = lines.iter().copied().enumerate();
    lines.filter_map(|(nth, line)| line.map(|line| (nth, line)))
}

pub(super) fn messages(canvas: &mut Canvas<'_>, page: &MessagesView) {
    title(canvas, MessagesView::TITLE);
    for (nth, line) in shown(&page.lines) {
        let row = row(ROWS, page.lines.len(), nth);
        frame(canvas, row);
        let style = bold(PageCaps::ROW, Theme::WHITE).left();
        let (left, room) = (row.x + 10.0, row.w - 20.0);
        let [named, text] = message(page, &line);
        canvas.text_fitted(pt(left, row.y + 15.0), style, room, &named);
        let small = bold(PageCaps::SMALL, Theme::LABEL).left();
        for (nth, line) in wrapped(canvas, small, room, &text).iter().enumerate() {
            let y = row.y + 36.0 + 17.0 * nth as f32;
            canvas.text_fitted(pt(left, y), small, room, line);
        }
    }
}

/// The title of a line in the list, and the text under it.
fn message(page: &MessagesView, line: &MessageLine) -> [String; 2] {
    let message = match line {
        MessageLine::Unit(message) => *message,
        MessageLine::Crew(words) => {
            return [MessagesView::OF_THE_CREW, words.as_str()].map(str::to_owned);
        }
    };
    let mut text = message.text(page.name).to_string();
    if let (Message::ParallelEnds, Some(left)) = (message, page.parallel_ends) {
        text.truncate(text.trim_end_matches('.').len());
        text.push_str(&format!(" in {:.0} seconds.", left.get()));
    }
    [message.title(page.name).to_string(), text]
}

/// `text` in lines no wider than `room`.
pub(super) fn wrapped(canvas: &mut Canvas<'_>, style: Text, room: f32, text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let Some(line) = lines.last_mut() else {
            continue;
        };
        let longer = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || canvas.width(style, &longer) <= room {
            *line = longer;
        } else {
            lines.push(word.to_owned());
        }
    }
    lines
}

pub(super) fn of_finding(page: &FindView) -> Vec<Key> {
    let keys = page.keys.into_iter().enumerate();
    keys.map(|(nth, key)| {
        let place = FIND.cell([2, 2], [nth % 2, nth / 2], 20.0);
        Key::words(place, key.as_str(), Touch::FindBy(key))
    })
    .collect()
}

pub(super) fn finding(canvas: &mut Canvas<'_>, page: &FindView) {
    title_in_the_middle(canvas, page.title());
}

pub(super) fn of_recent(page: &RecentView, writing: &Writing) -> Vec<Key> {
    let lines = shown(&page.lines);
    lines
        .map(|(nth, frequency)| {
            let row = row(ROWS, page.lines.len(), nth);
            let place = Rect::centred(row.centre(), 172.0, row.h);
            Key::words(place, writing.frequency(frequency), Touch::Line(nth))
        })
        .collect()
}

pub(super) fn recent(canvas: &mut Canvas<'_>, page: &RecentView) {
    title(canvas, page.title());
}

/// The key at the end of an entry: its frequency, or the way to its several ones.
pub(super) fn leads(entry: &EntryLine, writing: &Writing) -> String {
    entry.frequency().map_or_else(
        || in_lines(EntryLine::SEVERAL),
        |frequency| writing.frequency(frequency),
    )
}

/// The keys of stations that stand in a list.
pub(super) fn of_stations<const N: usize>(
    entries: &[Option<EntryLine>; N],
    writing: &Writing,
) -> Vec<Key> {
    let lines = shown(entries);
    lines
        .map(|(nth, entry)| {
            let [_, key] = parts(row(ROWS, N, nth));
            Key::words(key, leads(&entry, writing), Touch::Line(nth))
        })
        .collect()
}

pub(super) fn nearest(canvas: &mut Canvas<'_>, page: &NearestFrequenciesView, writing: &Writing) {
    let kind = page.filter.as_str();
    let radio = side(page.filter.side());
    title(canvas, &format!("Nearest {kind} {radio} FREQs"));
    stations(canvas, &page.lines, writing);
}

fn stations<const N: usize>(
    canvas: &mut Canvas<'_>,
    entries: &[Option<EntryLine>; N],
    writing: &Writing,
) {
    for (nth, entry) in shown(entries) {
        let row = row(ROWS, N, nth);
        frame(canvas, row);
        let [room, _] = parts(row);
        station(canvas, room, &entry, writing);
    }
}

const fn side(side: Side) -> &'static str {
    match side {
        Side::Com => "COM",
        Side::Nav => "NAV",
    }
}

/// How wide the part of a row with the way to a station is.
pub(super) const WAY: f32 = 96.0;

/// A station with its name, and the way to it.
fn station(canvas: &mut Canvas<'_>, room: Rect, line: &EntryLine, writing: &Writing) {
    let entry = &line.entry;
    let rule = room.right() - WAY;
    let left = room.x + 7.0;
    let [upper, lower] = [room.y + 20.0, room.y + 49.0];
    let large = bold(PageCaps::VALUE, Theme::WHITE);
    let wide = rule - left - 6.0;
    canvas.text_fitted(pt(left, upper), large.left(), wide, entry.station.as_str());
    let small = bold(PageCaps::LABEL, Theme::WHITE);
    canvas.text_fitted(pt(left, lower), small.left(), wide, entry.name.as_str());
    let ends = [pt(rule, room.y + 5.0), pt(rule, room.bottom() - 5.0)];
    canvas.path(&ends, EDGE, Theme::RULE);
    let place = Rect::new(rule, room.y, WAY, room.h);
    let to = (Some(entry.distance), line.bearing, entry.ahead);
    way(canvas, place, to, writing);
}

/// How far away something is, the bearing to it, and an arrow for where it lies from the way the
/// aircraft flies.
pub(super) fn way(
    canvas: &mut Canvas<'_>,
    place: Rect,
    (distance, bearing, ahead): (Option<Miles>, Option<Angle>, Option<Direction>),
    writing: &Writing,
) {
    let right = place.right() - 8.0;
    let [upper, lower] = [place.y + 20.0, place.y + 49.0];
    let style = bold(PageCaps::LABEL, Theme::WHITE).right();
    let far = writing.distance_or_dashes(distance);
    measured(canvas, pt(right, upper), style, place.w - 14.0, &far);
    canvas.text_fitted(pt(right, lower), style, 50.0, &angle(bearing));
    if let Some(ahead) = ahead {
        needle(canvas, pt(place.x + 20.0, lower), ahead.get() as f32);
    }
}

/// An arrow that points where a station lies, `ahead_deg` clockwise from the flight.
pub(super) fn needle(canvas: &mut Canvas<'_>, centre: Point, ahead_deg: f32) {
    const LONG: f32 = 11.0;
    let towards = |turned_deg: f32| (ahead_deg + turned_deg).to_radians();
    let tip = polar(centre, LONG, towards(0.0));
    let foot = polar(centre, LONG, towards(180.0));
    canvas.path(&[foot, tip], 2.0, Theme::CYAN);
    let barbs = [-35.0, 35.0].map(|deg| polar(centre, 4.0, towards(deg)));
    let [left, right] = barbs;
    canvas.polygon(&[tip, right, left], Theme::CYAN);
}

pub(super) fn of_station(page: &StationView, writing: &Writing) -> Vec<Key> {
    let mut keys = Vec::new();
    for (nth, entry) in shown(&page.lines) {
        let [room, key] = parts(row(ROWS, page.lines.len(), nth));
        if entry.has_more() {
            let name = entry.entry.name.as_str().to_owned();
            let look = Look::Titled(name, EntryLine::MORE);
            keys.push(Key::new(room.inset(1.0), look, Touch::MoreInformation(nth)));
        }
        keys.push(Key::words(key, leads(&entry, writing), Touch::Line(nth)));
    }
    keys
}

pub(super) fn of_details(page: &DetailsView, writing: &Writing) -> Vec<Key> {
    vec![detailed(page.frequency, Touch::DetailedFrequency, writing)]
}

/// The key with the frequency on the page with all that is known of it.
pub(super) fn detailed(frequency: Frequency, touch: Touch, writing: &Writing) -> Key {
    let place = Rect::new(330.0, 40.0, 130.0, 64.0);
    let value = writing.frequency(frequency);
    Key::new(place, Look::Value("Frequency".to_owned(), value), touch)
}

pub(super) fn station_page(canvas: &mut Canvas<'_>, page: &StationView) {
    title_in_the_middle(canvas, &format!("{} Frequencies", page.station.as_str()));
    for (nth, entry) in shown(&page.lines) {
        let row = row(ROWS, page.lines.len(), nth);
        frame(canvas, row);
        if !entry.has_more() {
            name_in(canvas, row, entry.entry.name.as_str());
        }
    }
}

/// What a frequency is for, in its `row`.
pub(super) fn name_in(canvas: &mut Canvas<'_>, row: Rect, name: &str) {
    let [room, _] = parts(row);
    let at = pt(room.x + 7.0, room.centre().y);
    let style = bold(PageCaps::TITLE, Theme::WHITE).left();
    canvas.text_fitted(at, style, room.w - 14.0, name);
}

pub(super) fn details(canvas: &mut Canvas<'_>, page: &DetailsView) {
    let details = page.details.as_ref().map(|details| details.as_str());
    narrative(canvas, page.station.as_str(), details);
}

/// All that is known of a frequency, under the name of what has it.
pub(super) fn narrative(canvas: &mut Canvas<'_>, name: &str, details: Option<&str>) {
    title_in_the_middle(canvas, name);
    let label = bold(PageCaps::LABEL, Theme::LABEL).left();
    canvas.text(pt(90.0, 130.0), label, "Narrative");
    let words = details.unwrap_or("None");
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    for (nth, line) in wrapped(canvas, style, 370.0, words).iter().enumerate() {
        canvas.text_fitted(pt(90.0, 154.0 + 22.0 * nth as f32), style, 370.0, line);
    }
}

pub(super) fn plan(canvas: &mut Canvas<'_>, page: &PlanView, writing: &Writing) {
    title(canvas, &format!("Flight Plan {} FREQs", side(page.side)));
    if !page.has_plan {
        canvas.text(MIDDLE, bold(PageCaps::ROW, Theme::WHITE), PlanView::EMPTY);
    }
    stations(canvas, &page.lines, writing);
}

/// The frequency of a line of the crew's own, and the key 'Edit' beside it.
fn own_keys(row: Rect) -> [Rect; 2] {
    let inside = row.inset(3.0);
    let (rest, edit) = inside.split_left(inside.w - 66.0);
    let (_, frequency) = rest.split_left(rest.w - 110.0);
    [frequency.inset(1.0), edit.inset(1.0)]
}

pub(super) fn of_owns(page: &OwnsView, writing: &Writing) -> Vec<Key> {
    let mut keys = vec![Key::words(ADD, OwnsView::ADD, Touch::AddOwn)];
    for (nth, own) in shown(&page.lines) {
        let [frequency, edit] = own_keys(row(OWN, page.lines.len(), nth));
        let written = writing.frequency(own.frequency);
        keys.push(Key::words(frequency, written, Touch::Line(nth)));
        keys.push(Key::words(edit, "Edit", Touch::EditOwn(nth)));
    }
    keys
}

pub(super) fn owns(canvas: &mut Canvas<'_>, page: &OwnsView) {
    title(canvas, page.title());
    for (nth, own) in shown(&page.lines) {
        let row = row(OWN, page.lines.len(), nth);
        frame(canvas, row);
        let at = pt(row.x + 10.0, row.centre().y);
        let style = bold(PageCaps::ROW, Theme::WHITE).left();
        canvas.text_fitted(at, style, 180.0, own.name.as_str());
    }
    if page.lines.iter().all(Option::is_none) {
        let style = bold(PageCaps::ROW, Theme::WHITE);
        canvas.text(OWN.centre(), style, OwnsView::EMPTY);
    }
}

pub(super) fn of_own(page: &OwnView, side: Side, writing: &Writing) -> Vec<Key> {
    let places =
        [0, 1].map(|column| Rect::new(80.0, 82.0, 388.0, 64.0).cell([2, 1], [column, 0], 16.0));
    let [name, frequency] = places;
    let written = if page.name.is_empty() {
        "________"
    } else {
        page.name.as_str()
    };
    let named = Look::Value("Name".to_owned(), written.to_owned());
    let value = writing.frequency_or_dashes(side, page.frequency);
    let tuned = Look::Value("Frequency".to_owned(), value);
    vec![
        Key::new(name, named, Touch::OwnName),
        Key::new(frequency, tuned, Touch::OwnFrequency),
    ]
}

pub(super) fn own(canvas: &mut Canvas<'_>, page: &OwnView) {
    if page.is_stored {
        title_in_the_middle(canvas, &format!("Edit User FREQ: {}", page.name.as_str()));
    } else {
        title_in_the_middle(canvas, OwnsView::ADD);
    }
}

/// Where the values in view stand.
pub(super) const fn values_of(page: &ChoiceView) -> Rect {
    match page.setting {
        Setting::Field(..) => UNDER_TABS,
        _ => VALUES,
    }
}

pub(super) fn of_choice(page: &ChoiceView) -> Vec<Key> {
    let mut keys = Vec::new();
    if let Setting::Field(of, shown) = page.setting {
        let tabs: Vec<_> = FieldTab::ALL.iter().filter(|tab| of.takes(**tab)).collect();
        for (nth, tab) in tabs.iter().copied().enumerate() {
            let place = TABS.cell([tabs.len(), 1], [nth, 0], 4.0);
            let look = Look::Words(tab.as_str().to_owned(), *tab == shown);
            keys.push(Key::new(place, look, Touch::Tab(*tab)));
        }
    }
    for (nth, (place, words, is_chosen)) in shown(&page.lines) {
        let look = Look::Words(words.to_owned(), is_chosen);
        let row = row(values_of(page), page.setting.in_view(), nth);
        keys.push(Key::new(row, look, Touch::Choice(place)));
    }
    keys
}

/// The words of the figures where they have the list, and words like them for the others.
pub(super) fn choice(canvas: &mut Canvas<'_>, page: &ChoiceView) {
    let of = match page.setting {
        Setting::Scale => "CDI Scale",
        Setting::TimeFormat => "Time Format",
        Setting::Surface => "Runway Surface",
        Setting::Altitude => "Altitude/Vertical Speed Units",
        Setting::Distance => "Distance/Speed Units",
        Setting::Fuel => "Fuel Units",
        Setting::NavAngle => "NAV Angle Units",
        Setting::Position => "Position Format",
        Setting::Pressure => "Pressure Units",
        Setting::Temperature => "Temperature Units",
        Setting::Field(..) => "User Field",
        Setting::Map(item) => item.as_str(),
        Setting::PlanColumn(_) => "Field Type",
    };
    title_in_the_middle(canvas, &format!("Select {of}"));
}
