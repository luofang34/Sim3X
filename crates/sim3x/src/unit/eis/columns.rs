//! The temperatures of all the cylinders in one box: a column for each exhaust, and a white
//! bar across it for the head, by the bands of the heads.

use sim_glass::{Canvas, Lost, Rect, Theme, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::{BandKind, EngineValue, ExhaustProbes, Gauge};

use super::bar::{NAME_DOWN, title};
use super::places::Across;
use super::scale::{BAND, LINE, band_colour, upright};
use super::shown::shown;
use super::{PEAKED, column};

/// How far beneath the name of the heads the box begins, how high it is, and how far beneath
/// its foot the exhaust is lettered.
const BOX_DOWN: f32 = 11.5;
const BOX_H: f32 = 83.0;
const EXHAUST_DOWN: f32 = 12.5;
/// How far the lines across the box end before its right side.
const SHORT: f32 = 6.0;
/// What of the box the columns leave free: at its left, where the bands are, and at both its
/// sides together.
const FREE_LEFT: f32 = 20.5;
const FREE: f32 = 26.0;
/// How much of its share of the room a column takes, and the bar of the head across it, and
/// the height of that bar.
const COLUMN: f32 = 22.0 / 39.0;
const HEAD: f32 = 30.0 / 39.0;
const HEAD_H: f32 = 4.0;

/// Draws them with the hottest head above the box and the hottest exhaust beneath it.
pub(super) fn draw(c: &mut Canvas<'_>, area: Rect, across: Across, suite: &Suite, now_s: f64) {
    let limits = &suite.aircraft.engine;
    if !limits.probes.any() {
        return;
    }
    let ends = across.ends.map(|x| area.x + x);
    let [left, right] = ends;
    let down = area.y + NAME_DOWN;
    let whole = Rect::new(left, down + BOX_DOWN, right - left, BOX_H);
    let lines = [
        (EngineValue::HeadTemperature, down),
        (
            EngineValue::ExhaustTemperature,
            whole.bottom() + EXHAUST_DOWN,
        ),
    ];
    for (value, down) in lines {
        if let Some(shown) = shown(suite, value) {
            let letters = shown.letters(now_s);
            title(c, ends, down, across.within, &shown, letters);
        }
    }
    grid(c, whole);
    exhausts(c, whole, suite);
    if limits.probes.heads() > 0 {
        bands(c, whole, &limits.cht);
        heads(c, whole, suite);
    }
}

/// How far up the box `value` is on `gauge`.
fn height(whole: Rect, gauge: &Gauge, value: f64) -> f32 {
    whole.bottom() - whole.h * gauge.fraction(value) as f32
}

/// The box with the lines at its quarters.
fn grid(c: &mut Canvas<'_>, whole: Rect) {
    let (left, right) = (whole.x, whole.right());
    let (top, foot) = (whole.y, whole.bottom());
    for part in [0.25, 0.5, 0.75] {
        let y = foot - whole.h * part;
        c.line(pt(left + BAND, y), pt(right - SHORT, y), LINE, Theme::EDGE);
    }
    for [from, to] in [
        [pt(left, top), pt(right - SHORT, top)],
        [pt(left, top), pt(left, foot)],
        [pt(right, top), pt(right, foot)],
        [pt(left, foot), pt(right, foot)],
    ] {
        c.line(from, to, LINE, Theme::WHITE);
    }
}

/// The bands of the heads at the left of the box, and their limits across it.
fn bands(c: &mut Canvas<'_>, whole: Rect, gauge: &Gauge) {
    for band in &gauge.bands {
        let Some(colour) = band_colour(band.kind) else {
            continue;
        };
        let (from, to) = (
            height(whole, gauge, band.from),
            height(whole, gauge, band.to),
        );
        upright(c, Rect::new(whole.x, to, BAND, from - to), colour);
        if band.kind != BandKind::Normal && band.from > gauge.low {
            let ends = [pt(whole.x, from), pt(whole.right() - SHORT, from)];
            c.path(&ends, LINE, colour);
        }
    }
}

/// The place of cylinder `index`, counted from zero, as wide as `part` of its share of the
/// room for `count`, and as high as the box.
fn place(whole: Rect, index: usize, count: usize, part: f32) -> Rect {
    let share = (whole.w - FREE) / count.max(1) as f32;
    let middle = whole.x + FREE_LEFT + share * (index as f32 + 0.5);
    let wide = share * part;
    Rect::new(middle - wide / 2.0, whole.y, wide, whole.h)
}

/// How many cylinders have a place.
fn cylinders(suite: &Suite) -> usize {
    let probes = &suite.aircraft.engine.probes;
    let exhausts = match probes.exhaust() {
        ExhaustProbes::Cylinders(count) => count,
        ExhaustProbes::TurbineInlet => 0,
    };
    probes.heads().max(exhausts).into()
}

/// A column for each exhaust, in the colour of lean assist once it has peaked. What is
/// measured for all cylinders together has none, only its figure.
fn exhausts(c: &mut Canvas<'_>, whole: Rect, suite: &Suite) {
    let limits = &suite.aircraft.engine;
    let ExhaustProbes::Cylinders(measured) = limits.probes.exhaust() else {
        return;
    };
    let count = cylinders(suite);
    let lean = suite.engine.lean.as_ref();
    let readings = suite.sensed.engine.egt_f.iter();
    for (index, reading) in readings.take(measured.into()).enumerate() {
        let place = place(whole, index, count, COLUMN);
        let Some(value) = *reading else {
            c.lost(place, Lost::GAUGE, |_| {});
            continue;
        };
        let top = height(whole, &limits.egt, value);
        let rising = Rect::new(place.x, top, place.w, whole.bottom() - top);
        let peak = lean.and_then(|lean| lean.cylinders.get(index)?.peak_f);
        if peak.is_some() {
            column(c, rising, PEAKED);
        } else {
            upright(c, rising, Theme::GREEN);
        }
    }
}

/// The bar of each head.
fn heads(c: &mut Canvas<'_>, whole: Rect, suite: &Suite) {
    let limits = &suite.aircraft.engine;
    let count = cylinders(suite);
    let measured = usize::from(limits.probes.heads());
    let readings = suite.sensed.engine.cht_f.iter();
    for (index, reading) in readings.take(measured).enumerate() {
        let place = place(whole, index, count, HEAD);
        let Some(value) = *reading else {
            c.lost(place, Lost::GAUGE, |_| {});
            continue;
        };
        let at = pt(place.centre().x, height(whole, &limits.cht, value));
        let bar = Rect::centred(at, place.w, HEAD_H);
        c.fill(bar.inset(-1.0), Theme::BLACK);
        c.fill(bar, Theme::WHITE);
    }
}
