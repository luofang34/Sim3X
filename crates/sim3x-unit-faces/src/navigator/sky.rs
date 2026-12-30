//! The page with the satellites (sec. 16.1.2).

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{
    BarInk, GpsStatusView, Quality, SATELLITES, Satellite, SystemKey, SystemPage,
};

use super::measured::measured;
use super::settings::{name, title};
use super::writing::Writing;
use crate::faces::bold;

/// The sky: its ground, its middle and its outer circle, which is the horizon.
const SKY: Rect = Rect::new(72.0, 26.0, 124.0, 126.0);
const HORIZON: f32 = 52.0;
/// The columns of the values with the room in them, and the rows of their names. A value stands
/// under its name. The place is lower than the row beside it, as it has two lines.
const COLUMNS: [[f32; 2]; 3] = [[206.0, 124.0], [340.0, 68.0], [412.0, 56.0]];
const ROWS: [f32; 3] = [35.0, 77.0, 119.0];
const PLACE: f32 = 86.0;
const UNDER: f32 = 19.0;
/// The line between what the receiver has found and how good it is.
const BETWEEN: Rect = Rect::new(334.0, 30.0, 1.0, 118.0);
/// The bars: the room for the highest, and how far under them the numbers stand.
const BARS: Rect = Rect::new(74.0, 162.0, 394.0, 66.0);
const NUMBERS: f32 = 10.0;
/// The parts into which lines divide the height of a full bar.
const PARTS: u8 = 4;

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &GpsStatusView, writing: &Writing) {
    title(canvas, &name(SystemPage::Main(SystemKey::GpsStatus)));
    sky(canvas, &page.satellites);
    values(canvas, page, writing);
    bars(canvas, &page.satellites);
}

const fn colour(ink: BarInk) -> Rgba8 {
    match ink {
        BarInk::Grey => Theme::DISABLED,
        BarInk::Yellow => Theme::YELLOW,
        BarInk::HatchedCyan | BarInk::Cyan => Theme::CYAN,
        BarInk::Green => Theme::GREEN,
    }
}

/// An arrow to the north, which is up, over its letter.
fn north(canvas: &mut Canvas<'_>) {
    let tip = pt(SKY.x + 13.5, SKY.y + 9.5);
    let corners = [
        tip,
        pt(tip.x + 3.7, tip.y + 4.4),
        pt(tip.x - 3.7, tip.y + 4.4),
    ];
    canvas.polygon(&corners, Theme::WHITE);
    let foot = pt(tip.x, tip.y + 8.8);
    canvas.line(pt(tip.x, tip.y + 4.0), foot, 2.6, Theme::WHITE);
    let style = bold(PageCaps::UNIT, Theme::WHITE);
    canvas.text(pt(tip.x, tip.y + 14.5), style, "N");
}

/// North is at the top and the zenith in the middle.
fn sky(canvas: &mut Canvas<'_>, satellites: &[Option<Satellite>; SATELLITES]) {
    canvas.rounded(SKY, 6.0, Some(Theme::BLACK), None);
    let middle = SKY.centre();
    for radius in [HORIZON, HORIZON / 2.0] {
        canvas.ring(middle, radius, 1.0, Theme::FRAME);
    }
    north(canvas);
    for satellite in satellites.iter().flatten() {
        if let Some([right, up]) = satellite.place() {
            let [right, up] = [right, up].map(|part| part as f32 * HORIZON);
            tag(canvas, pt(middle.x + right, middle.y - up), satellite);
        }
    }
}

/// The number of a satellite where it stands. One that is only looked for is grey.
fn tag(canvas: &mut Canvas<'_>, at: Point, satellite: &Satellite) {
    let ink = satellite.tracking.bar().map_or(Theme::DISABLED, colour);
    let over = Rect::centred(at, 18.0, 12.0);
    canvas.rounded(over, 4.0, Some(ink), Some((1.0, Theme::BLACK)));
    let style = bold(PageCaps::UNIT, Theme::BLACK);
    canvas.text_fitted(at, style, 16.0, &format!("{:02}", satellite.number));
}

fn values(canvas: &mut Canvas<'_>, page: &GpsStatusView, writing: &Writing) {
    let [[left, wide], middle, right] = COLUMNS;
    let [upper, lower, last] = ROWS;
    value(
        canvas,
        pt(left, upper),
        wide,
        "GPS Solution",
        page.solution.as_str(),
    );
    let [latitude, longitude] = page.position.map_or(
        ["_ __\u{b0}__.__'".to_owned(), "____\u{b0}__.__'".to_owned()],
        |position| position.map(|angle| angle.to_string()),
    );
    value(canvas, pt(left, PLACE), wide, "Position", &latitude);
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    let under = pt(left, PLACE + 2.0 * UNDER);
    canvas.text_fitted(under, style, wide, &longitude);
    canvas.fill(BETWEEN, Theme::FRAME);
    let quality = |written: &dyn Fn(Quality) -> Option<String>| {
        let quality = page.quality.and_then(written);
        quality.unwrap_or_else(|| "____".to_owned())
    };
    let given = [
        (
            middle,
            upper,
            "EPU",
            quality(&|it| Some(format!("{:.2} NM", it.uncertainty_nm))),
        ),
        (
            right,
            upper,
            "HDOP",
            quality(&|it| it.dilution.map(|times| format!("{times:.1}"))),
        ),
        (
            middle,
            lower,
            "VFOM",
            quality(&|it| Some(writing.height(it.vertical_ft))),
        ),
        (
            right,
            lower,
            "HFOM",
            quality(&|it| Some(writing.height(it.horizontal_ft))),
        ),
    ];
    for ([x, room], y, name, written) in given {
        value(canvas, pt(x, y), room, name, &written);
    }
    let ([from, _], [to, wide]) = (middle, right);
    let room = to + wide - from;
    let label = bold(PageCaps::LABEL, Theme::LABEL).left();
    canvas.text_fitted(pt(from, last), label, room, "Phase of Flight");
    let phase = page.phase.as_ref().map_or("____", |phase| phase.as_str());
    let ink = if page.phase.is_some() {
        Theme::GREEN
    } else {
        Theme::WHITE
    };
    let style = bold(PageCaps::ROW, ink).left();
    measured(canvas, pt(from, last + UNDER), style, room, phase);
}

/// A name, and under it a value.
fn value(canvas: &mut Canvas<'_>, at: Point, room: f32, name: &str, written: &str) {
    let label = bold(PageCaps::LABEL, Theme::LABEL).left();
    canvas.text_fitted(at, label, room, name);
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    measured(canvas, pt(at.x, at.y + UNDER), style, room, written);
}

/// One bar for each satellite, as high as its signal is strong, before the lines by which its
/// height is judged.
fn bars(canvas: &mut Canvas<'_>, satellites: &[Option<Satellite>; SATELLITES]) {
    canvas.rounded(
        BARS.inset(-2.0),
        5.0,
        Some(Theme::BLACK),
        Some((1.0, Theme::EDGE)),
    );
    for part in 1..PARTS {
        let y = BARS.y + BARS.h * f32::from(part) / f32::from(PARTS);
        canvas.fill(Rect::new(BARS.x, y, BARS.w, 0.5), Theme::EDGE);
    }
    for (nth, satellite) in satellites.iter().enumerate() {
        let place = BARS.cell([SATELLITES, 1], [nth, 0], 4.0);
        let under = pt(place.centre().x, BARS.bottom() + NUMBERS);
        let style = bold(PageCaps::SMALL, Theme::WHITE);
        let Some(satellite) = satellite else {
            measured(canvas, under, style, place.w, "__");
            continue;
        };
        canvas.text(under, style, &format!("{:02}", satellite.number));
        let Some(ink) = satellite.tracking.bar() else {
            continue;
        };
        let high = place.h * (satellite.strength as f32).clamp(0.0, 1.0);
        let (_, bar) = place.split_bottom(high);
        if ink == BarInk::HatchedCyan {
            hatched(canvas, bar, colour(ink));
        } else {
            canvas.fill(bar, colour(ink));
        }
        if satellite.is_corrected {
            let at = pt(bar.centre().x, BARS.bottom() - 8.0);
            canvas.text(at, bold(PageCaps::UNIT, Theme::BLACK), "D");
        }
    }
}

fn hatched(canvas: &mut Canvas<'_>, bar: Rect, ink: Rgba8) {
    const APART: f32 = 8.0;
    canvas.frame(bar, 1.5, ink);
    let count = (bar.h / APART) as u32;
    for nth in 1..=count {
        let y = bar.y + APART * nth as f32;
        let ends = [pt(bar.x, y), pt(bar.right(), y - APART)];
        canvas.path(&ends, 1.5, ink);
    }
}
