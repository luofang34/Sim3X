//! What the satellite receiver hears.

use std::f32::consts::FRAC_PI_2;

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, Ui, polar, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::calendar;
use sim3x_avionics::sensed::{Reception, Satellite};
use sim3x_avionics::suite::settings::TimeFormat;

use super::super::super::act::Act;
use super::super::super::fields;
use super::super::super::forms;
use super::super::super::style::bold;

/// Height of the panel of the figure on page 30. What is on ours lies as much further down
/// as ours is higher.
const PANEL_H: f32 = 379.5;
/// The constellation: the middle of it from the corner of the panel, and its radius, pixels.
const SKY: [f32; 3] = [142.5, 68.5, 53.2];
/// Size of the square of a satellite, pixels.
const SQUARE: [f32; 2] = [21.0, 16.0];
/// Where the middle line of the date and the time is, where their names end and the values
/// begin, and from one line to the next, pixels.
const CLOCK: [f32; 4] = [79.6, 367.0, 373.0, 19.5];
/// The line that tells how far the receiver has come.
const STATUS: f32 = 158.0;
/// How far behind it the word stands that tells of a position from elsewhere, pixels.
const BESIDE: f32 = 14.0;
/// The bars of the strengths: where a full one begins and all of them end, and where the
/// first place begins.
const FULL: [f32; 2] = [174.8, 349.2];
const FIRST: f32 = 9.5;
/// The part of a place a bar has, and the parts the lines behind the bars divide it into.
const FILLED: f32 = 0.88;
const PARTS: u8 = 7;
/// Places for bars there are at least.
const BARS: usize = 12;
/// A bar at its sides and in its middle, of a satellite that is used and of another.
const USED: [Rgba8; 2] = [Rgba8::rgb(0, 134, 52), Theme::GREEN];
const USABLE: [Rgba8; 2] = [Rgba8::rgb(104, 106, 108), Rgba8::rgb(172, 174, 176)];

/// The three stages in which the page shows how far the receiver has come with a satellite.
enum Stage {
    /// There is no bar.
    Sought,
    /// The bar is gray.
    Usable,
    /// The bar is green.
    Used,
}

/// The guide has a gray bar only once the data are collected. It has no stage for a satellite that
/// contradicts the others: assumed to be gray, since the receiver has its data.
fn stage(satellite: &Satellite) -> Stage {
    match satellite.reception {
        Reception::Sought | Reception::Collecting => Stage::Sought,
        Reception::Excluded | Reception::Ready => Stage::Usable,
        Reception::Used => Stage::Used,
    }
}

/// The time with its seconds, as the pilot has set the clock up, and the half of the day.
fn time(suite: &Suite, utc_s: f64) -> (String, &'static str) {
    let twelve = suite.settings.time.format == TimeFormat::Twelve;
    let universal = suite.settings.time.format == TimeFormat::Utc;
    let at = utc_s
        + if universal {
            0.0
        } else {
            fields::offset_s(suite)
        };
    let [hour, minute, second] = calendar::time_of_day(at);
    if !twelve {
        return (format!("{hour:02}:{minute:02}:{second:02}"), "");
    }
    let half = if hour < 12 { "AM" } else { "PM" };
    let hour = if hour % 12 == 0 { 12 } else { hour % 12 };
    (format!("{hour}:{minute:02}:{second:02}"), half)
}

/// The constellation, the date and the time, how far the receiver has come, and the
/// strength of each satellite.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, suite: &Suite, panel: Rect) {
    let longer = panel.h / PANEL_H;
    let down = |y: f32| panel.y + y * longer;
    let [x, y, radius] = SKY;
    sky(ui, suite, pt(panel.x + x, down(y)), radius * longer);
    clock(ui, suite, pt(panel.x, down(CLOCK[0])));
    let status = pt(panel.centre().x, down(STATUS));
    let words = suite.receiver.state.text();
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    ui.canvas.text(status, style, words);
    // The receiver tells of itself while the position is the navigator's.
    if suite.fms.navigator.lends_position {
        let ends = status.x + ui.canvas.width(style, words) / 2.0;
        ui.canvas
            .text(pt(ends + BESIDE, status.y), style.left(), "External");
    }
    let [top, base] = FULL.map(down);
    let x = panel.x + FIRST;
    let bars = Rect::new(x, top, panel.right() - 7.5 - x, base - top);
    signals(ui, suite, bars);
}

/// The date and the time, by the pilot's clock and everywhere.
fn clock(ui: &mut Ui<'_, '_, Act>, suite: &Suite, from: Point) {
    let utc_s = suite.sensed.utc_s;
    let date = utc_s.map_or_else(|| "__-___-__".to_owned(), |utc| fields::day(suite, utc));
    let now = utc_s.map_or_else(|| ("__:__:__".to_owned(), ""), |utc| time(suite, utc));
    let universal = utc_s.map_or_else(
        || "__:__".to_owned(),
        |utc| {
            let [hour, minute, _] = calendar::time_of_day(utc);
            format!("{hour:02}:{minute:02}")
        },
    );
    let [_, ends, begins, apart] = CLOCK;
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let (time, half) = &now;
    let lines = [
        ("Date", (date.as_str(), "")),
        ("Time", (time.as_str(), *half)),
        ("", (universal.as_str(), "UTC")),
    ];
    for ((name, value), row) in lines.into_iter().zip([-1.0, 0.0, 1.0]) {
        let y = from.y + row * apart;
        ui.canvas.text(pt(from.x + ends, y), style.right(), name);
        forms::measured_from(ui, pt(from.x + begins, y), style.left(), value);
    }
}

/// Each satellite where it stands: the rim is the horizon, the inner circle 45° above it.
fn sky(ui: &mut Ui<'_, '_, Act>, suite: &Suite, centre: Point, radius: f32) {
    for circle in [radius, radius * 0.5] {
        ui.canvas.ring(centre, circle, 1.2, Theme::FRAME);
    }
    let point = [[0.0, -2.0], [2.0, 0.0], [0.0, 2.0], [-2.0, 0.0]];
    let point = point.map(|[x, y]| pt(centre.x + x, centre.y + y));
    ui.canvas.outline(&point, 1.0, Theme::FRAME);
    for (name, angle) in ["N", "E", "S", "W"].into_iter().zip(0_u8..) {
        let angle = f32::from(angle) * FRAC_PI_2;
        let at = polar(centre, radius, angle);
        // The rim is open where they stand.
        ui.canvas.fill(Rect::centred(at, 16.0, 16.0), Theme::WINDOW);
        ui.canvas
            .text(at, bold(PageCaps::LABEL, Theme::WHITE), name);
    }
    for satellite in &suite.sensed.satellites {
        let out = radius * (1.0 - satellite.elevation_deg / 90.0).clamp(0.0, 1.0);
        let at = polar(centre, out, satellite.azimuth_deg.to_radians());
        let (ground, letters) = match stage(satellite) {
            Stage::Used => (Theme::GREEN, Theme::BLACK),
            Stage::Usable => (Theme::DISABLED, Theme::BLACK),
            Stage::Sought => (Theme::BLACK, Theme::LABEL),
        };
        let [wide, tall] = SQUARE;
        ui.canvas.fill(Rect::centred(at, wide, tall), ground);
        let prn = format!("{:02}", satellite.prn);
        ui.canvas.text(at, bold(PageCaps::SMALL, letters), &prn);
    }
}

/// A bar of the strength of each satellite that the receiver has.
fn signals(ui: &mut Ui<'_, '_, Act>, suite: &Suite, area: Rect) {
    let heard = &suite.sensed.satellites;
    let count = heard.len().max(BARS);
    for part in 1..PARTS {
        let y = area.bottom() - area.h * f32::from(part) / f32::from(PARTS);
        let line = [pt(area.x - 2.0, y), pt(area.right(), y)];
        ui.canvas.path(&line, 1.0, Theme::EDGE);
    }
    // The last bar ends where the lines do.
    let wide = area.w / (count as f32 - 1.0 + FILLED);
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    for index in 0..count {
        let x = area.x + index as f32 * wide;
        let at = pt(x + wide * FILLED / 2.0, area.bottom() + 11.5);
        let Some(satellite) = heard.get(index) else {
            ui.canvas.text(at, style, "--");
            continue;
        };
        ui.canvas.text(at, style, &format!("{:02}", satellite.prn));
        let ink = match stage(satellite) {
            Stage::Used => USED,
            Stage::Usable => USABLE,
            Stage::Sought => continue,
        };
        let tall = area.h * satellite.bar();
        let bar = Rect::new(x, area.bottom() - tall, wide * FILLED, tall);
        pillar(ui.canvas, bar, ink);
    }
}

/// A bar with the light on its middle.
fn pillar(c: &mut Canvas<'_>, bar: Rect, [sides, middle]: [Rgba8; 2]) {
    let half = bar.w / 2.0;
    for (x, from, to) in [(bar.x, sides, middle), (bar.x + half, middle, sides)] {
        // Shades run downward: here, across.
        c.placed(pt(x, bar.bottom()), -FRAC_PI_2, |c| {
            c.shade(Rect::new(0.0, 0.0, bar.h, half), from, to);
        });
    }
}
