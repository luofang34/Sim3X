//! The gauges of the strip with a level scale, and those with a figure alone.

use sim_glass::{Canvas, GroupId, Lost, PageCaps, Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::aircraft::Gauge;
use sim3x_avionics::sensed::EngineSensors;

use super::super::style::bold;
use super::places::Across;
use super::scale::{self, Run, Scale};
use super::shown::Shown;
use super::{PEAK, delta, judged};

/// How far down its part of the strip a gauge is lettered.
pub(super) const NAME_DOWN: f32 = 25.5;
/// How far beneath the name the bands begin, with a pointer from above and with one from each
/// side.
const BAND_DOWN: [f32; 2] = [18.5, 24.0];
/// The place of a figure without a scale.
const FIGURE: [f32; 2] = [44.0, 18.0];
/// Between the scales of the two tanks.
const TANKS_APART: f32 = 20.0;

/// The left and the right end of a gauge on `area`, and how far down it is lettered.
fn ends(area: Rect, across: Across) -> ([f32; 2], f32) {
    (across.ends.map(|x| area.x + x), area.y + NAME_DOWN)
}

/// The name of a gauge and its figure on one line, `down` the screen. A name whose value is a
/// difference has the sign of one before it.
pub(super) fn title(
    c: &mut Canvas<'_>,
    [left, right]: [f32; 2],
    down: f32,
    within: [f32; 2],
    (shown, now_s): (&Shown<'_>, f64),
) {
    let [name_in, figure_in] = within;
    let mut from = left + name_in;
    if shown.above.is_some() {
        from = delta(c, pt(from, down), PageCaps::LABEL, shown.ink());
    }
    let style = bold(PageCaps::LABEL, shown.ink()).left();
    c.text(pt(from, down), style, shown.name);
    if let Some((figure, colour)) = shown.figure(now_s) {
        let style = bold(PageCaps::LABEL, colour).right().of(GroupId::Engine);
        c.text(pt(right - figure_in, down), style, &figure);
    }
}

/// The scale of a gauge that is lettered so far `down`, from `left` to `right`.
const fn scale_of([left, right]: [f32; 2], down: f32, both: bool) -> Scale {
    let [single, double] = BAND_DOWN;
    let beneath = if both { double } else { single };
    Scale {
        band: Rect::new(left, down + beneath, right - left, scale::BAND),
        run: Run::Level,
        both,
    }
}

/// The colour of a pointer at `value`: red while the figure of a warning flashes away. Yellow
/// too for one of `several`, since the letters do not tell which of them is meant.
fn body(gauge: &Gauge, value: f64, several: bool, now_s: f64) -> Rgba8 {
    match judged(gauge, value, now_s) {
        (_, true) => Theme::RED,
        (Theme::YELLOW, _) if several => Theme::YELLOW,
        _ => Theme::WHITE,
    }
}

/// The name and the figure alone.
pub(super) fn text(
    c: &mut Canvas<'_>,
    area: Rect,
    across: Across,
    shown: &Shown<'_>,
    now_s: f64,
) {
    let (ends, down) = ends(area, across);
    title(c, ends, down, across.within, (shown, now_s));
    if shown.value.is_none() {
        let [_, right] = ends;
        let [wide, high] = FIGURE;
        let place = Rect::new(right - wide, down - high / 2.0, wide, high);
        c.lost(place, Lost::GAUGE, |_| {});
    }
}

/// A scale with a pointer beneath the name and the figure.
pub(super) fn draw(
    c: &mut Canvas<'_>,
    area: Rect,
    across: Across,
    shown: &Shown<'_>,
    now_s: f64,
) {
    let (ends, down) = ends(area, across);
    let gauge = shown.gauge;
    let scale = scale_of(ends, down, false);
    title(c, ends, down, across.within, (shown, now_s));
    scale.draw(c, gauge);
    if let Some(value) = shown.value {
        let letter = shown.cylinder.map(|cylinder| cylinder.to_string());
        let body = body(gauge, value, false, now_s);
        let letter = letter.as_deref().unwrap_or_default();
        scale.point(c, (gauge, value), false, (body, letter));
    } else {
        c.lost(scale.share(0, 1), Lost::GAUGE, |c| scale.draw(c, gauge));
    }
    if let Some(peak) = shown.peak {
        hollow(c, pt(scale.at(gauge, peak), scale.band.bottom()));
    }
}

/// The hollow pointer at a peak, above a scale and pointing down at `tip`.
fn hollow(c: &mut Canvas<'_>, tip: Point) {
    let corners = [
        tip,
        pt(tip.x - 8.0, tip.y - 14.0),
        pt(tip.x + 8.0, tip.y - 14.0),
    ];
    c.outline(&corners, 4.0, Theme::BLACK);
    c.outline(&corners, 2.0, PEAK);
}

/// What the two tanks hold, each with the letter in its pointer.
const fn tanks(sensors: &EngineSensors) -> [(Option<f64>, &'static str); 2] {
    [(sensors.fuel_left_gal, "L"), (sensors.fuel_right_gal, "R")]
}

/// Both tanks on one scale, one pointing at it from above and one from below.
pub(super) fn together(
    c: &mut Canvas<'_>,
    area: Rect,
    across: Across,
    (gauge, sensors): (&Gauge, &EngineSensors),
    now_s: f64,
) {
    let (ends, down) = ends(area, across);
    let values = tanks(sensors);
    let ([left, _], [name_in, _]) = (ends, across.within);
    let style = bold(PageCaps::LABEL, Theme::WHITE).left();
    c.text(pt(left + name_in, down), style, "FUEL QTY");
    let scale = scale_of(ends, down, true);
    scale.draw(c, gauge);
    // Each of two values has its own half, beneath the pointer of the other.
    for (index, _) in (0_u8..).zip(values).filter(|(_, tank)| tank.0.is_none()) {
        let part = scale.share(index, values.len());
        c.lost(part, Lost::GAUGE, |c| scale.draw(c, gauge));
    }
    for (index, (value, letter)) in values.into_iter().enumerate() {
        if let Some(value) = value {
            let body = body(gauge, value, true, now_s);
            scale.point(c, (gauge, value), index > 0, (body, letter));
        }
    }
}

/// Each tank on a scale of its own, with its figure at the outer end of their name.
pub(super) fn apart(
    c: &mut Canvas<'_>,
    area: Rect,
    across: Across,
    (gauge, sensors): (&Gauge, &EngineSensors),
    now_s: f64,
) {
    let ([left, right], down) = ends(area, across);
    let values = tanks(sensors);
    let [name_in, figure_in] = across.within;
    let (from, to) = (left + name_in, right - figure_in);
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    c.text(pt((left + right) / 2.0, down), style, "FUEL GAL");
    let wide = (right - left - TANKS_APART) / 2.0;
    let sides = [
        ([left, left + wide], pt(from, down), style.left()),
        ([right - wide, right], pt(to, down), style.right()),
    ];
    for ((value, letter), (ends, corner, style)) in values.into_iter().zip(sides) {
        let scale = scale_of(ends, down, false);
        scale.draw(c, gauge);
        let Some(value) = value else {
            c.lost(scale.share(0, 1), Lost::GAUGE, |c| scale.draw(c, gauge));
            continue;
        };
        let body = body(gauge, value, true, now_s);
        scale.point(c, (gauge, value), false, (body, letter));
        let (colour, hidden) = judged(gauge, value, now_s);
        if !hidden {
            let style = style.coloured(colour).of(GroupId::Engine);
            c.text(corner, style, &format!("{value:.0}"));
        }
    }
}
