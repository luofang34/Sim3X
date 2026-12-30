//! The pages with what is known of a waypoint (sec. 7).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_lines::{Direction, Miles};
use sim3x_navigator::{
    AirportKey, AirportView, Angle, EntryLine, InfoKey, InfoTouch, InfoView, Lights, PointView,
    RunwayFacts, RunwayView, RunwaysView, Service, ServicesView, Touch, Traffic, VrpsView,
    WaypointKind,
};

mod reports;

use super::airspace;
use super::entries::{self, ROWS, VALUES, frame, needle, parts, row, rule, shown};
use super::keys::{Key, Look};
use super::measured::measured;
use super::settings::{tiles, title};
use super::signs::{body, symbol, waypoint};
use super::user;
use super::writing::{Writing, angle};
use crate::faces::bold;

/// The key with the waypoint, and what stands under it.
const CHOSEN: Rect = Rect::new(76.0, 6.0, 210.0, 58.0);
const UNDER: Rect = Rect::new(82.0, 68.0, 204.0, 100.0);
/// How far apart the lines there are.
const LINE: f32 = 19.0;
/// The keys under those, side by side.
const KEYS: Rect = Rect::new(76.0, 176.0, 210.0, 70.0);
/// The way to the waypoint, where it lies, and what is nearest to it.
const WAY: Rect = Rect::new(300.0, 6.0, 166.0, 58.0);
const POSITION: Rect = Rect::new(300.0, 74.0, 166.0, 52.0);
const NEAREST: Rect = Rect::new(300.0, 136.0, 166.0, 104.0);
/// The keys of an airport: four in the upper row and four in the lower.
/// Exact placement of `VRPs` is assumed: fig. 7-4 shows seven keys.
const UPPER: Rect = Rect::new(76.0, 76.0, 396.0, 78.0);
const LOWER: Rect = Rect::new(76.0, 166.0, 396.0, 78.0);
const UPPER_KEYS: usize = 4;
/// More of an airport: what it is over the line, and its figures under it.
const AIRPORT: Rect = Rect::new(84.0, 30.0, 380.0, 122.0);
const FIGURES: Rect = Rect::new(84.0, 160.0, 210.0, 84.0);
const PLACE: Rect = Rect::new(306.0, 160.0, 158.0, 84.0);
/// The runway at the left edge, where the figure has a map beside it.
const RUNWAY: Rect = Rect::new(78.0, 32.0, 150.0, 56.0);
const RUNWAY_WORDS: Rect = Rect::new(78.0, 96.0, 150.0, 84.0);
const LIGHTS: Rect = Rect::new(78.0, 188.0, 150.0, 56.0);

const fn touch(touch: InfoTouch) -> Touch {
    Touch::Info(touch)
}

pub(super) fn keys(page: &InfoView, writing: &Writing) -> Vec<Key> {
    match page {
        InfoView::Menu => {
            let mut all = InfoKey::ALL.into_iter();
            let rows: [[_; 4]; 2] = core::array::from_fn(|_| core::array::from_fn(|_| all.next()));
            tiles(&rows, |key| (key.as_str(), touch(InfoTouch::Menu(key))))
        }
        InfoView::Point(page) => of_point(page, writing),
        InfoView::User(page) => user::of_point(page),
        InfoView::Airport(_) => Vec::new(),
        InfoView::Runway(page) => of_runway(&page.runway, writing),
        InfoView::Runways(page) => of_runways(page),
        InfoView::Services(page) => of_services(page, writing),
        InfoView::Vrps(page) => of_vrps(page),
        InfoView::Weather(_) | InfoView::Notices(_) => Vec::new(),
        InfoView::Airspace(page) => airspace::of_one(page),
        InfoView::Service(page) => {
            let touch = touch(InfoTouch::Detailed);
            vec![entries::detailed(page.service.frequency, touch, writing)]
        }
    }
}

fn of_point(page: &PointView, writing: &Writing) -> Vec<Key> {
    let choose = touch(InfoTouch::Waypoint);
    let mut keys = vec![match page.chosen {
        Some(_) => Key::new(CHOSEN, Look::Bare, choose),
        None => Key::words(CHOSEN, InfoView::EMPTY, choose),
    }];
    if page.kind == WaypointKind::Airport {
        let airport = page.keys.iter().flatten().enumerate();
        keys.extend(airport.map(|(nth, (key, works))| of_airport(nth, *key).working(*works)));
        return keys;
    }
    if page.chosen.is_some() {
        let place = |column| KEYS.cell([2, 1], [column, 0], 10.0);
        let preview = AirportKey::Preview.as_str();
        keys.push(Key::words(place(0), preview, touch(InfoTouch::Preview)));
        if let Some(frequency) = page.frequency {
            let value = Look::Value(FREQUENCY.to_owned(), writing.frequency(frequency));
            keys.push(Key::new(place(1), value, touch(InfoTouch::Frequency)));
        }
    }
    keys
}

const FREQUENCY: &str = "Frequency";

fn of_airport(nth: usize, key: AirportKey) -> Key {
    let place = match nth.checked_sub(UPPER_KEYS) {
        None => UPPER.cell([UPPER_KEYS, 1], [nth, 0], 10.0),
        Some(nth) => LOWER.cell([AirportKey::ALL.len() - UPPER_KEYS, 1], [nth, 0], 10.0),
    };
    Key::words(place, key.as_str(), touch(InfoTouch::Airport(key)))
}

fn of_runway(runway: &RunwayFacts, writing: &Writing) -> Vec<Key> {
    let value = |name: &str, value| Look::Value(name.to_owned(), value);
    let mut keys = vec![Key::new(
        RUNWAY,
        value("Runway", ends(&runway.ends)),
        touch(InfoTouch::Runway),
    )];
    if let Lights::Piloted(frequency) = runway.lights {
        let look = value("PCL", writing.frequency(frequency));
        keys.push(Key::new(LIGHTS, look, touch(InfoTouch::Lights)));
    }
    keys
}

fn ends([first, second]: &[sim3x_navigator::Text<4>; 2]) -> String {
    format!("{}/{}", first.as_str(), second.as_str())
}

fn of_runways(page: &RunwaysView) -> Vec<Key> {
    let lines = shown(&page.lines);
    lines
        .map(|(nth, (place, names, is_chosen))| {
            let look = Look::Words(ends(&names), is_chosen);
            let row = row(VALUES, page.lines.len(), nth);
            Key::new(row, look, touch(InfoTouch::Choose(place)))
        })
        .collect()
}

fn of_services(page: &ServicesView, writing: &Writing) -> Vec<Key> {
    let mut keys = Vec::new();
    for (nth, service) in shown(&page.lines) {
        let [room, key] = parts(row(ROWS, page.lines.len(), nth));
        if service.details.is_some() {
            let look = Look::Titled(service.name.as_str().to_owned(), EntryLine::MORE);
            keys.push(Key::new(room.inset(1.0), look, touch(InfoTouch::More(nth))));
        }
        let words = writing.frequency(service.frequency);
        keys.push(Key::words(key, words, touch(InfoTouch::Service(nth))));
    }
    keys
}

fn of_vrps(page: &VrpsView) -> Vec<Key> {
    shown(&page.lines)
        .map(|(nth, _)| {
            Key::new(
                row(VALUES, page.lines.len(), nth),
                Look::Bare,
                touch(InfoTouch::Vrp(nth)),
            )
        })
        .collect()
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &InfoView, writing: &Writing) {
    match page {
        InfoView::Menu => title(canvas, InfoView::MENU),
        InfoView::Point(page) => point(canvas, page, writing),
        InfoView::User(page) => user::point_page(canvas, page, writing),
        InfoView::Airport(page) => airport(canvas, page, writing),
        InfoView::Runway(page) => runway(canvas, page, writing),
        InfoView::Runways(_) => title(canvas, RunwaysView::TITLE),
        InfoView::Services(page) => services(canvas, page),
        InfoView::Vrps(page) => title(canvas, &format!("{} - Nearest VRPs", page.airport.as_str())),
        InfoView::Weather(page) => reports::weather(canvas, page),
        InfoView::Notices(page) => reports::notices(canvas, page),
        InfoView::Airspace(page) => airspace::one(canvas, page, writing),
        InfoView::Service(page) => {
            let Service { name, details, .. } = &page.service;
            let details = details.as_ref().map(|details| details.as_str());
            entries::narrative(canvas, name.as_str(), details);
        }
    }
}

/// The sign that stands on the key of a frequency on which aircraft tell each other where they are
/// (sec. 7.2.5), and the ident, name, and symbol on each nearest-VRP row (sec. 7.2.9, fig. 7-16).
pub(super) fn over(canvas: &mut Canvas<'_>, page: &InfoView) {
    if let InfoView::Vrps(page) = page {
        for (nth, vrp) in shown(&page.lines) {
            let cell = row(VALUES, page.lines.len(), nth);
            let words = [vrp.waypoint.ident.as_str(), vrp.name.as_str()];
            let colours = [Theme::WHITE, Theme::WHITE];
            let left = cell.x + 8.0;
            let room = cell.w - 46.0;
            let ident_style = bold(PageCaps::ROW, colours[0]).left();
            let name_style = bold(PageCaps::LABEL, colours[1]).left();
            let y_top = cell.y + cell.h * 0.34;
            let y_bot = cell.y + cell.h * 0.72;
            canvas.text_fitted(pt(left, y_top), ident_style, room, words[0]);
            if !words[1].is_empty() {
                canvas.text_fitted(pt(left, y_bot), name_style, room, words[1]);
            }
            symbol(canvas, pt(cell.right() - 20.0, y_top), vrp.waypoint.kind);
        }
        return;
    }
    let InfoView::Services(page) = page else {
        return;
    };
    for (nth, service) in shown(&page.lines) {
        if service.is_common {
            let [_, key] = parts(row(ROWS, page.lines.len(), nth));
            let at = pt(key.right() - 12.0, key.bottom() - 12.0);
            canvas.disc(at, 7.5, Theme::WHITE);
            canvas.text(at, bold(PageCaps::SMALL, Theme::BLACK), "C");
        }
    }
}

/// A point of the page, with its symbol and the word for what it is behind its identifier.
fn point(canvas: &mut Canvas<'_>, page: &PointView, writing: &Writing) {
    if let Some(chosen) = &page.chosen {
        body(canvas, CHOSEN);
        let words = [chosen.ident.as_str(), page.name.as_str()];
        let colours = [Theme::CYAN, Theme::WHITE];
        if page.what.is_empty() {
            waypoint(canvas, CHOSEN, words, Some(chosen.kind), colours);
        } else {
            waypoint(canvas, CHOSEN, words, None, colours);
            let y = CHOSEN.y + CHOSEN.h * 0.32;
            symbol(canvas, pt(CHOSEN.x + 112.0, y), chosen.kind);
            let style = bold(PageCaps::LABEL, Theme::WHITE).left();
            canvas.text_fitted(pt(CHOSEN.x + 126.0, y), style, 78.0, page.what.as_str());
        }
    }
    way(
        canvas,
        WAY,
        (page.distance, page.bearing, page.ahead),
        writing,
    );
    if page.kind == WaypointKind::Airport {
        return;
    }
    if let Some(position) = &page.position {
        rule(canvas, POSITION);
        two_lines(
            canvas,
            POSITION.centre(),
            position.map(|part| part.to_string()),
        );
    }
    let words = lines_under(page);
    for (nth, words) in words.iter().filter(|words| !words.is_empty()).enumerate() {
        let at = pt(UNDER.x, UNDER.y + LINE * (nth as f32 + 0.5));
        let style = bold(PageCaps::LABEL, Theme::WHITE).left();
        canvas.text_fitted(at, style, UNDER.w, words);
    }
    nearest(canvas, page, writing);
    if let (Some(khz), None) = (page.khz, page.frequency) {
        // No radio is tuned to it, so it is no key.
        let place = KEYS.cell([2, 1], [1, 0], 10.0);
        labelled(canvas, place, FREQUENCY, &format!("{khz}.0"));
    }
}

/// What the figures have there of ranges and beacons.
fn lines_under(page: &PointView) -> [String; 4] {
    let class = page.class.as_str();
    let [class, variation] = match (page.kind, page.variation_deg) {
        (WaypointKind::Vor, variation) => [
            if class.is_empty() {
                String::new()
            } else {
                format!("VOR Class: {class}")
            },
            variation.map_or_else(String::new, |east| {
                let side = if east.round() < 0.0 { 'W' } else { 'E' };
                format!("Station Declination: {:.0}\u{b0}{side}", east.abs())
            }),
        ],
        _ => [class.to_owned(), String::new()],
    };
    let [city, area] = [page.city.as_str(), page.area.as_str()];
    [city.to_owned(), area.to_owned(), class, variation]
}

/// The way to a waypoint in `place`.
pub(super) fn way(
    canvas: &mut Canvas<'_>,
    place: Rect,
    (distance, bearing, ahead): (Option<Miles>, Option<Angle>, Option<Direction>),
    writing: &Writing,
) {
    let label = bold(PageCaps::LABEL, Theme::LABEL).left();
    let value = bold(PageCaps::ROW, Theme::WHITE).right();
    let rows = [
        ("DIS:", writing.distance_or_dashes(distance)),
        ("BRG:", angle(bearing)),
    ];
    for (nth, (name, written)) in rows.iter().enumerate() {
        let row = place.cell([1, 2], [0, nth], 0.0);
        let y = row.centre().y;
        canvas.text(pt(row.x + 4.0, y), label, name);
        measured(canvas, pt(row.right() - 4.0, y), value, 100.0, written);
    }
    if let Some(ahead) = ahead {
        let y = place.cell([1, 2], [0, 1], 0.0).centre().y;
        needle(canvas, pt(place.x + 76.0, y), ahead.get() as f32);
    }
}

fn nearest(canvas: &mut Canvas<'_>, page: &PointView, writing: &Writing) {
    let Some(beside) = &page.nearest else {
        return;
    };
    rule(canvas, NEAREST);
    let row = |nth| NEAREST.inset(6.0).cell([1, 3], [0, nth], 0.0);
    let label = bold(PageCaps::LABEL, Theme::LABEL);
    canvas.text_fitted(row(0).centre(), label, NEAREST.w, page.nearest_title());
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let at = row(1).centre();
    canvas.text_fitted(pt(at.x - 8.0, at.y), style, 90.0, beside.ident.as_str());
    symbol(canvas, pt(at.x + 46.0, at.y), beside.kind);
    let last = row(2);
    let y = last.centre().y;
    let far = writing.distance_or_dashes(beside.distance);
    measured(canvas, pt(last.x + 4.0, y), style.left(), 84.0, &far);
    let bearing = angle(beside.bearing);
    canvas.text_fitted(pt(last.right() - 4.0, y), style.right(), 60.0, &bearing);
}

fn two_lines(canvas: &mut Canvas<'_>, middle: Point, [upper, lower]: [String; 2]) {
    let style = bold(PageCaps::ROW, Theme::WHITE);
    for (up, words) in [(-11.0, upper), (11.0, lower)] {
        canvas.text_fitted(pt(middle.x, middle.y + up), style, POSITION.w - 8.0, &words);
    }
}

/// A name over a value, where neither is a key.
fn labelled(canvas: &mut Canvas<'_>, place: Rect, name: &str, value: &str) {
    let middle = place.centre();
    let label = bold(PageCaps::LABEL, Theme::LABEL);
    canvas.text_fitted(pt(middle.x, middle.y - 13.0), label, place.w, name);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(pt(middle.x, middle.y + 11.0), style, place.w, value);
}

fn airport(canvas: &mut Canvas<'_>, page: &AirportView, writing: &Writing) {
    let waypoint = &page.place.waypoint;
    let ident = waypoint.ident.as_str();
    title(canvas, &format!("{ident} Information"));
    let left = AIRPORT.x + 4.0;
    let line = |nth: usize| AIRPORT.cell([1, 4], [0, nth], 0.0).centre().y;
    let large = bold(PageCaps::TITLE, Theme::WHITE).left();
    canvas.text_fitted(pt(left, line(0)), large, 120.0, ident);
    symbol(canvas, pt(left + 152.0, line(0)), waypoint.kind);
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    canvas.text_fitted(pt(left + 170.0, line(0)), style, 180.0, page.what.as_str());
    let words = [
        page.place.name.as_str(),
        page.city.as_str(),
        page.area.as_str(),
    ];
    let words = words.iter().filter(|words| !words.is_empty());
    for (nth, words) in words.enumerate() {
        canvas.text_fitted(pt(left, line(nth + 1)), style, AIRPORT.w - 8.0, words);
    }
    rule(
        canvas,
        Rect {
            y: 156.0,
            ..AIRPORT
        },
    );
    let height = page.elevation_ft.map(|feet| writing.height(feet));
    let fuel = page.fuel.map(|fuel| fuel.as_str().to_owned());
    let rows = [
        ("Elevation:", height),
        ("Fuel:", fuel),
        ("Time:", page.ahead_min.map(ahead)),
    ];
    for (nth, (name, value)) in rows.into_iter().enumerate() {
        let row = FIGURES.cell([1, 3], [0, nth], 0.0);
        let y = row.centre().y;
        let label = bold(PageCaps::LABEL, Theme::LABEL).left();
        canvas.text(pt(row.x + 4.0, y), label, name);
        let value = value.unwrap_or_else(|| "____".to_owned());
        measured(canvas, pt(row.right(), y), style.right(), 120.0, &value);
    }
    let [latitude, longitude] = &page.position;
    let written = [latitude.to_string(), longitude.to_string()];
    two_lines(canvas, PLACE.centre(), written);
}

/// How far a clock is ahead of coordinated universal time (fig. 7-5).
fn ahead(minutes: i16) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let minutes = minutes.unsigned_abs();
    match [minutes / 60, minutes % 60] {
        [hours, 0] => format!("UTC {sign}{hours}"),
        [hours, minutes] => format!("UTC {sign}{hours}:{minutes:02}"),
    }
}

/// The words of the figures (fig. 7-9 and 7-15), and words like them for the others.
fn runway(canvas: &mut Canvas<'_>, page: &RunwayView, writing: &Writing) {
    title(canvas, &format!("{} Runways", page.airport.as_str()));
    let RunwayFacts {
        ends,
        size_ft,
        surface,
        traffic,
        lights,
    } = &page.runway;
    let [long, wide] = size_ft.map(|feet| writing.height(feet));
    let turns = |way: &Traffic| match way {
        Traffic::Left => "Left",
        Traffic::Right => "Right",
    };
    let [first, second] = ends;
    let traffic = match traffic {
        [None, None] => String::new(),
        [Some(one), Some(other)] if one == other => format!("{} Traffic", turns(one)),
        [one, other] => {
            let of = |end: &sim3x_navigator::Text<4>, way: &Option<Traffic>| {
                let way = way.as_ref().map_or("____", turns);
                format!("{} {way}", end.as_str())
            };
            format!("{}, {}", of(first, one), of(second, other))
        }
    };
    let words = [
        format!("{long} x {wide}"),
        format!("{} Surface", surface.as_str()),
        traffic,
    ];
    for (nth, words) in words.iter().enumerate() {
        let row = RUNWAY_WORDS.cell([1, 3], [0, nth], 0.0);
        let style = bold(PageCaps::LABEL, Theme::WHITE);
        measured(canvas, row.centre(), style, row.w, words);
    }
    let lights = match lights {
        Lights::Piloted(_) => return,
        Lights::None => "No Lights",
        Lights::PartTime => "Part Time Lights",
        Lights::FullTime => "Full Time Lights",
        Lights::Unknown => "Lights Unknown",
    };
    labelled(canvas, LIGHTS, "Lighting", lights);
}

fn services(canvas: &mut Canvas<'_>, page: &ServicesView) {
    title(canvas, &format!("{} Frequencies", page.of.as_str()));
    for (nth, service) in shown(&page.lines) {
        let row = row(ROWS, page.lines.len(), nth);
        frame(canvas, row);
        if service.details.is_none() {
            entries::name_in(canvas, row, service.name.as_str());
        }
    }
}
