//! The gauges of the strip with a level scale, and those with a figure alone.

use sim_glass::{Canvas, GroupId, Lost, PageCaps, Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::aircraft::Gauge;
use sim3x_avionics::sensed::EngineSensors;

use super::super::style::bold;
use super::places::Across;
use super::scale::{self, Run, Scale};
use super::shown::{Letters, Shown};
use super::{PEAK, delta, judged};

/// How far down its part of the strip a gauge is lettered.
pub(super) const NAME_DOWN: f32 = 25.5;
/// How far beneath the name the bands begin, with a pointer from above and with one from each
/// side.
const BAND_DOWN: [f32; 2] = [18.5, 24.0];
/// Height of the plate beneath the name and the figure, and how far it reaches past them.
const PLATE_H: f32 = 18.0;
const PLATE_PAST: f32 = 2.0;
/// Between the scales of the two tanks.
const TANKS_APART: f32 = 20.0;

/// The left and the right end of a gauge on `area`, and how far down it is lettered.
fn ends(area: Rect, across: Across) -> ([f32; 2], f32) {
    (across.ends.map(|x| area.x + x), area.y + NAME_DOWN)
}

/// The name of a gauge and its figure on one line, `down` the screen, on their plate if they
/// have one. A name whose value is a difference has the sign of one before it.
pub(super) fn title(
    c: &mut Canvas<'_>,
    [left, right]: [f32; 2],
    down: f32,
    within: [f32; 2],
    shown: &Shown<'_>,
    letters: Letters,
) {
    let [name_in, figure_in] = within;
    let (from, to) = (left + name_in, right - figure_in);
    plate(c, [from, to], down, letters);
    let from = if shown.above.is_some() {
        delta(c, pt(from, down), PageCaps::LABEL, letters.ink)
    } else {
        from
    };
    let style = bold(PageCaps::LABEL, letters.ink);
    c.text(pt(from, down), style.left(), shown.name);
    if let Some(figure) = shown.figure() {
        c.text(pt(to, down), style.right().of(GroupId::Engine), &figure);
    }
}

/// The plate beneath letters that stand between `from` and `to`.
fn plate(c: &mut Canvas<'_>, [from, to]: [f32; 2], down: f32, letters: Letters) {
    if let Some(colour) = letters.plate {
        let wide = to - from + 2.0 * PLATE_PAST;
        let top = down - PLATE_H / 2.0;
        c.fill(Rect::new(from - PLATE_PAST, top, wide, PLATE_H), colour);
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

/// The colour of a pointer at `value`: red in turn with the plate of a warning. Yellow too for
/// one of `several`, since the letters do not tell which of them is meant.
fn body(gauge: &Gauge, value: f64, several: bool, now_s: f64) -> Rgba8 {
    match judged(gauge, value, now_s) {
        (_, true) => Theme::RED,
        (Theme::YELLOW, _) if several => Theme::YELLOW,
        _ => Theme::WHITE,
    }
}

/// The name and the figure alone.
pub(super) fn text(c: &mut Canvas<'_>, area: Rect, across: Across, shown: &Shown<'_>, now_s: f64) {
    let (ends, down) = ends(area, across);
    title(c, ends, down, across.within, shown, shown.letters(now_s));
    if shown.value.is_none() {
        let [_, right] = ends;
        let place = Rect::new(right - 44.0, down - PLATE_H / 2.0, 44.0, PLATE_H);
        c.lost(place, Lost::GAUGE, |_| {});
    }
}

/// A scale with a pointer beneath the name and the figure.
pub(super) fn draw(c: &mut Canvas<'_>, area: Rect, across: Across, shown: &Shown<'_>, now_s: f64) {
    let (ends, down) = ends(area, across);
    let gauge = shown.gauge;
    let scale = scale_of(ends, down, false);
    title(c, ends, down, across.within, shown, shown.letters(now_s));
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
    let letters = Letters::of(gauge, &values.map(|(value, _)| value), Theme::WHITE, now_s);
    let [left, right] = ends;
    let [name_in, figure_in] = across.within;
    let (from, to) = (left + name_in, right - figure_in);
    plate(c, [from, to], down, letters);
    let style = bold(PageCaps::LABEL, letters.ink).left();
    c.text(pt(from, down), style, "FUEL QTY");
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
    let letters = Letters::of(gauge, &values.map(|(value, _)| value), Theme::WHITE, now_s);
    let [name_in, figure_in] = across.within;
    let (from, to) = (left + name_in, right - figure_in);
    plate(c, [from, to], down, letters);
    let style = bold(PageCaps::LABEL, letters.ink);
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
        c.text(corner, style.of(GroupId::Engine), &format!("{value:.0}"));
    }
}
