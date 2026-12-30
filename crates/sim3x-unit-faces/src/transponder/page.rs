//! The pages at the right of the screen, after the figures in 190-01499-00 Rev. H, sec. 3. What
//! has no figure there is taken to look like the others: the entry of a time, a switch that is
//! off or chosen, a message, and that an altitude is being left.

use sim_glass::{Align, Canvas, Point, Rect, Rgba8, pt};
use sim3x_transponder::{Fix, FlightIdChoice, Level, Message, Page, Watch};

use super::Palette;

/// The middle of the name of a page and of what it shows, and their heights.
const NAME: (Point, f32) = (pt(442.0, 36.0), 20.0);
const VALUE: (Point, f32) = (pt(442.0, 78.0), 32.0);
/// The room for the value.
const FIELD: Rect = Rect::new(306.0, 58.0, 270.0, 40.0);
/// What the unit of a value is lettered with.
const UNIT: f32 = 15.0;
/// The middles of the lines of a page with two values: where its names end and its values.
const ROWS: [f32; 2] = [36.0, 84.0];
const ROW_ENDS: [f32; 2] = [464.0, 566.0];
/// The bar at the right, the part of it that says which page it is, and the arrows at its ends.
const BAR: Rect = Rect::new(584.0, 26.0, 8.0, 74.0);
const THUMB: f32 = 26.0;
const ARROW: [f32; 2] = [7.0, 9.0];
/// The arrows beside something that is chosen from a list: their middle, and the feet of both.
const LIST_ARROWS: (f32, [f32; 2]) = (565.0, [71.0, 85.0]);

/// Draws `page`, which is at `place` in its group.
pub(super) fn draw(canvas: &mut Canvas<'_>, page: &Page, place: [usize; 2], p: Palette) {
    match *page {
        Page::FlightId(id) => shows(canvas, "FLIGHT ID", id.as_str(), p),
        Page::FlightIdChoice {
            choice,
            is_above,
            is_below,
        } => {
            name(canvas, "FLIGHT ID", p);
            chosen(canvas, said(&choice), p);
            list_arrows(canvas, [is_above, is_below], true, p);
        }
        // It takes the whole screen, and is drawn elsewhere.
        Page::FlightIdEntry(_) => return,
        Page::Broadcast { is_on, is_chosen } => switch(
            canvas,
            "1090ES TX CTRL",
            [if is_on { "ON" } else { "OFF" }, ""],
            is_chosen,
            p,
        ),
        Page::UpCounter(seconds) => shows(canvas, "UP COUNTER", &time(seconds), p),
        Page::DownCounter { left_s, is_lit } => {
            let left = if is_lit { time(left_s) } else { String::new() };
            shows(canvas, "DOWN COUNTER", &left, p);
        }
        Page::DownCounterEntry(places) => shows(canvas, "DOWN COUNTER", &entered(places), p),
        Page::FlightTimer(seconds) => shows(canvas, "FLIGHT TIMER", &time(seconds), p),
        Page::TripTimer(seconds) => shows(canvas, "TRIP TIMER", &time(seconds), p),
        Page::PressureAltitude(feet) => {
            switch(canvas, "PRESSURE ALT", [&number(feet), "ft"], false, p);
        }
        Page::AltitudeMonitor {
            watch,
            is_lit,
            is_chosen,
        } => {
            let feet = match watch {
                Watch::Off => None,
                Watch::By(feet) => Some(number(feet)),
            };
            let value = match &feet {
                _ if !is_lit => ["", ""],
                None => ["OFF", ""],
                Some(feet) => [feet, "ft"],
            };
            switch(canvas, "ALT MONITOR", value, is_chosen, p);
        }
        Page::LeavingAltitude { is_lit } => {
            if is_lit {
                two_lines(canvas, (NAME.0.x, 30.0), ["LEAVING", "ALTITUDE"], p);
            }
        }
        Page::OutsideAir { sat_c, dalt_ft } => {
            row(canvas, 0, "SAT", [&number(sat_c), "°C"], false, p);
            row(canvas, 1, "DALT", [&number(dalt_ft), "ft"], false, p);
        }
        Page::Backlight(level) => levels(canvas, "BACKLIGHT", level, p),
        Page::Contrast(level) => levels(canvas, "CONTRAST", level, p),
        Page::Messages { count, is_chosen } => {
            switch(canvas, "MESSAGES", [&count.to_string(), ""], is_chosen, p);
        }
        Page::Message {
            message,
            is_above,
            is_below,
        } => {
            two_lines(canvas, (434.0, 18.0), worded(message), p);
            list_arrows(canvas, [is_above, is_below], false, p);
        }
        Page::Position { fix, is_chosen } => {
            switch(canvas, "GPS STATUS", [found(fix), ""], is_chosen, p);
        }
        Page::PositionSource { is_in_use } => source(canvas, is_in_use, p),
    }
    bar(canvas, place, p);
}

fn name(canvas: &mut Canvas<'_>, name: &str, p: Palette) {
    let (at, size) = NAME;
    canvas.text(at, p.thin(size), name);
}

/// A page with a name and a value below it.
fn shows(canvas: &mut Canvas<'_>, named: &str, value: &str, p: Palette) {
    name(canvas, named, p);
    let (at, size) = VALUE;
    canvas.text_fitted(at, p.heavy(size), FIELD.w, value);
}

/// The same for a value with its unit, on which the cursor can be.
fn switch(
    canvas: &mut Canvas<'_>,
    named: &str,
    [value, unit]: [&str; 2],
    is_chosen: bool,
    p: Palette,
) {
    name(canvas, named, p);
    if is_chosen {
        chosen(canvas, value, p);
    } else {
        with_unit(canvas, VALUE.0, Align::Centre, [value, unit], p);
    }
}

/// A value with the cursor on it: background on foreground.
fn chosen(canvas: &mut Canvas<'_>, value: &str, p: Palette) {
    canvas.fill(FIELD, p.fg);
    let (at, size) = VALUE;
    canvas.text_fitted(at, p.heavy(size).coloured(p.bg), FIELD.w - 40.0, value);
}

fn with_unit(
    canvas: &mut Canvas<'_>,
    at: Point,
    align: Align,
    [value, unit]: [&str; 2],
    p: Palette,
) {
    let size = VALUE.1;
    canvas.runs(at, align, &[(p.heavy(size), value), (p.thin(UNIT), unit)]);
}

/// The `nth` line of a page that has two.
fn row(
    canvas: &mut Canvas<'_>,
    nth: usize,
    named: &str,
    value: [&str; 2],
    is_chosen: bool,
    p: Palette,
) {
    let [names_end, values_end] = ROW_ENDS;
    let y = ROWS.get(nth).copied().unwrap_or_default();
    canvas.text(pt(names_end, y), p.thin(NAME.1).right(), named);
    let end = pt(values_end, y);
    if is_chosen {
        let field = Rect::new(
            names_end + 10.0,
            y - 19.0,
            values_end - names_end - 4.0,
            38.0,
        );
        canvas.fill(field, p.fg);
        let dark = p.heavy(VALUE.1).coloured(p.bg);
        canvas.text(end, dark.right(), value[0]);
    } else {
        with_unit(canvas, end, Align::Right, value, p);
    }
}

fn levels(canvas: &mut Canvas<'_>, named: &str, level: Level, p: Palette) {
    row(canvas, 0, named, [&level.percent.to_string(), ""], false, p);
    let offset = level.offset.to_string();
    row(canvas, 1, "OFFSET", [&offset, ""], level.is_chosen, p);
}

/// Words in two lines around `middle`, of this `size`.
fn two_lines(canvas: &mut Canvas<'_>, (middle, size): (f32, f32), lines: [&str; 2], p: Palette) {
    for (y, line) in [42.0, 84.0].into_iter().zip(lines) {
        canvas.text(pt(middle, y), p.heavy(size), line);
    }
}

/// Where the position comes from. The guide shows this for more than one source; the unit has one.
fn source(canvas: &mut Canvas<'_>, is_in_use: bool, p: Palette) {
    let left = FIELD.x + 6.0;
    canvas.text(pt(left, 22.0), p.thin(18.0).left(), "SOURCE");
    canvas.fill(Rect::new(FIELD.x, 36.0, 150.0, 40.0), p.fg);
    let dark = p.heavy(VALUE.1).coloured(p.bg);
    canvas.text(pt(left, 56.0), dark.left(), "GPS 1");
    let use_it = if is_in_use {
        "IN USE: YES"
    } else {
        "IN USE: NO"
    };
    canvas.text(pt(left, 100.0), p.thin(22.0).left(), use_it);
}

/// Hours, minutes and seconds.
fn time(seconds: u32) -> String {
    let minutes = seconds / 60;
    format!(
        "{:02}:{:02}:{:02}",
        minutes / 60,
        minutes % 60,
        seconds % 60
    )
}

/// The same as far as it is entered.
fn entered(places: [Option<u8>; 6]) -> String {
    let figures = places.map(|place| place.map_or('_', |digit| char::from(b'0' + digit % 10)));
    let [h1, h2, m1, m2, s1, s2] = figures;
    format!("{h1}{h2}:{m1}{m2}:{s1}{s2}")
}

/// A number, or dashes where there is none.
fn number(value: Option<i32>) -> String {
    value.map_or_else(|| "---".to_owned(), |value| value.to_string())
}

fn said(choice: &FlightIdChoice) -> &str {
    match choice {
        FlightIdChoice::Edit => "EDIT",
        FlightIdChoice::Earlier(id) => id.as_str(),
        FlightIdChoice::ClearHistory => "CLR HIST",
    }
}

/// The words of table 7-1.
const fn worded(message: Message) -> [&'static str; 2] {
    match message {
        Message::TrafficAlerting => ["ADS-B In Traffic", "Alerting Failed"],
        Message::PositionInput => ["ADS-B Position", "Input Failed"],
        Message::PressureAltitude => ["Pressure Altitude", "Failed"],
    }
}

/// The guide shows the first of these; the others are assumed.
const fn found(fix: Fix) -> &'static str {
    match fix {
        Fix::Corrected => "3D DIFF",
        Fix::Satellites => "3D",
        Fix::None => "---",
    }
}

/// The arrows that say that there is more on a list, up and down.
fn list_arrows(canvas: &mut Canvas<'_>, there: [bool; 2], on_white: bool, p: Palette) {
    let colour = if on_white { p.bg } else { p.fg };
    let (middle, feet) = LIST_ARROWS;
    for ((is_there, foot), way) in there.into_iter().zip(feet).zip([-1.0, 1.0]) {
        if is_there {
            arrow(canvas, pt(middle, foot), way, colour);
        }
    }
}

/// An arrow that stands on `foot` and points up or down.
fn arrow(canvas: &mut Canvas<'_>, foot: Point, way: f32, colour: Rgba8) {
    let [half, high] = ARROW;
    let points = [
        pt(foot.x - half, foot.y),
        pt(foot.x, foot.y + way * high),
        pt(foot.x + half, foot.y),
    ];
    canvas.polygon(&points, colour);
}

/// The bar: its part goes down with the pages of the group.
fn bar(canvas: &mut Canvas<'_>, [nth, many]: [usize; 2], p: Palette) {
    let steps = many.saturating_sub(1).max(1) as f32;
    let down = (BAR.h - THUMB) * nth as f32 / steps;
    canvas.fill(Rect::new(BAR.x, BAR.y + down, BAR.w, THUMB), p.fg);
    let middle = BAR.centre().x;
    arrow(canvas, pt(middle, BAR.y - 4.0), -1.0, p.fg);
    arrow(canvas, pt(middle, BAR.bottom() + 4.0), 1.0, p.fg);
}

/// The letters over the keys from 0 to 9 (figure 3-2).
const LETTERS: [&str; 10] = [
    "ABC", "DEF", "GHI", "JKL", "MNO", "PQR", "STU", "VWX", "YZ", "",
];

/// The whole screen while a flight identification is entered (figure 3-2).
pub(super) fn entry(canvas: &mut Canvas<'_>, places: [Option<u8>; 8], p: Palette) {
    canvas.text(pt(4.0, 26.0), p.heavy(26.0).left(), "FLIGHT ID");
    let next = places.iter().position(Option::is_none);
    for (nth, place) in places.into_iter().enumerate() {
        let at = pt(376.0 + 30.0 * nth as f32, 26.0);
        let is_next = next == Some(nth);
        let colour = if is_next { p.bg } else { p.fg };
        if is_next {
            canvas.fill(Rect::centred(at, 28.0, 42.0), p.fg);
        }
        match place {
            Some(sign) => {
                let sign = char::from(sign).to_string();
                canvas.text(at, p.heavy(33.0), &sign);
            }
            None => canvas.fill(Rect::centred(pt(at.x, 42.0), 22.0, 4.0), colour),
        }
    }
    for (nth, letters) in LETTERS.into_iter().enumerate() {
        let x = 32.0 + 60.0 * nth as f32;
        canvas.text(pt(x, 74.0), p.thin(17.0), letters);
        canvas.text(pt(x, 104.0), p.thin(20.0), &nth.to_string());
    }
}
