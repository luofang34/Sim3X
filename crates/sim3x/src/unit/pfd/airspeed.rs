//! The airspeed tape.

use std::f32::consts::FRAC_PI_2;

use sim_glass::{
    Align, Canvas, FlightCaps, GroupId, LayerId, Lost, Point, Rect, Rgba8, Theme, Ui, polar, pt,
};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::SpeedMarks;
use sim3x_avionics::suite::afcs::Vertical;

use super::super::act::Act;
use super::super::drum::{self, Window};
use super::super::style::{PLATE, PLATE_EDGE, TAPE, flash, flight, unit};
use super::corners::{self, ROUND, SHARP};
use super::{Scene, framed};

/// Pixels a knot takes, or whatever else the airspeed is read in.
const PX_PER_KT: f32 = 4.0;
/// Below this the airspeed is not known, knots; the scale begins with it.
pub(super) const ALIVE_KT: f64 = 30.0;
/// Where the scale rests while there is no airspeed, knots.
pub(super) const RESTS_KT: f64 = 23.0;
/// Height of the readouts at the ends of the tape.
pub(super) const END_PX: f32 = 30.0;
/// Width of the coloured ranges.
const BAND_PX: f32 = 10.0;
/// How wide the marks of the scale are.
pub(super) const MARK_PX: f32 = 1.4;
/// What the marks are drawn with across the coloured ranges: they lighten a colour and darken
/// the white.
pub(super) const OVER_COLOUR: Rgba8 = Rgba8::rgba(255, 255, 255, 105);
pub(super) const OVER_WHITE: Rgba8 = Rgba8::rgba(0, 0, 0, 46);
/// How far apart the letters down a tape stand.
const LETTER_PX: f32 = 21.0;
/// Height of a line of the reference speeds listed on the scale.
const LISTED_PX: f32 = 17.0;

/// The true airspeed: dashes while it is too low to say anything, none without what it is
/// worked out from.
pub(super) fn true_airspeed(suite: &Suite) -> Option<String> {
    suite.flight.tas_kt?;
    let telling = suite.flight.telling_tas_kt();
    Some(telling.map_or_else(|| "___".to_owned(), |kt| format!("{kt:.0}")))
}

pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let tape = scene.at.airspeed;
    let suite = scene.suite;
    ui.canvas.layer(LayerId::Tapes);
    ui.canvas.fill(tape, TAPE);
    ends(ui, scene, tape, true);
    let middle = scene.at.centre.y;
    let Some(air) = suite.sensed.air else {
        let marks = |c: &mut Canvas<'_>| resting(c, tape, middle);
        return failed(ui, tape, ["AIRSPEED", "FAIL"], marks);
    };
    let ias = air.ias_kt;
    let unit = suite.aircraft.speed_unit;
    let shown = unit.of_kt(ias.max(RESTS_KT));
    let scale = |value: f64| middle - (value - shown) as f32 * PX_PER_KT;
    let y = |kt: f64| scale(unit.of_kt(kt));
    let speeds = &suite.aircraft.speeds;
    let limit_kt = speeds.never_exceed_in(&air);
    let edge = tape.right();
    ui.canvas.clipped(tape, |c| {
        for (from, to, colour, half) in bands(speeds) {
            let strip = Rect::new(
                if half { edge - 5.0 } else { edge - BAND_PX },
                y(to),
                if half { 5.0 } else { BAND_PX },
                y(from) - y(to),
            );
            c.fill(strip, colour);
        }
        if limit_kt < speeds.never_exceed_kt {
            lowered(c, tape, [limit_kt, speeds.never_exceed_kt].map(y));
        }
        let lowest = (unit.of_kt(ALIVE_KT) / 5.0).ceil() * 5.0;
        let first = (((shown - 40.0) / 5.0).floor() * 5.0).max(lowest) as i32;
        for step in 0..18 {
            let value = first + step * 5;
            let at = scale(f64::from(value));
            let long = if value % 10 == 0 { 16.0 } else { 13.0 };
            let kt = unit.to_kt(f64::from(value));
            mark(c, pt(edge, at), long - BAND_PX, speeds, kt);
            if value % 10 == 0 {
                let style = flight(FlightCaps::TAPE, Theme::WHITE)
                    .right()
                    .of(GroupId::Air);
                c.text(pt(edge - 30.5, at), style, &value.to_string());
            }
        }
    });
    barber(ui, scene, y(speeds.never_exceed_kt));
    trend(ui, scene, ias);
    if ias < ALIVE_KT {
        listed(ui, scene);
    } else {
        flags(ui, scene, &y);
    }
    reference(ui, scene, &y);
    pointer(ui, scene, ias, limit_kt);
}

/// The true airspeed above `tape` and the speed over the ground beneath it, on plates that
/// go on into it if they are `joined` to it.
pub(super) fn ends(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, tape: Rect, joined: bool) {
    let sensed = &scene.suite.sensed;
    let tas = true_airspeed(scene.suite);
    let above = Rect::new(tape.x, tape.y - END_PX, tape.w, END_PX);
    readout(ui, (above, joined), "TAS", tas, Theme::WHITE);
    let ground = sensed.gps.map(|fix| format!("{:.0}", fix.ground_speed_kt));
    let below = Rect::new(tape.x, tape.bottom(), tape.w, END_PX);
    readout(ui, (below, joined), "GS", ground, Theme::MAGENTA);
}

/// A mark of the scale at `kt`, which reaches `beyond` the coloured ranges.
fn mark(c: &mut Canvas<'_>, end: Point, beyond: f32, speeds: &SpeedMarks, kt: f64) {
    let part = |from: f32, wide: f32| Rect::new(from, end.y - MARK_PX / 2.0, wide, MARK_PX);
    let ranges = end.x - BAND_PX;
    c.fill(part(ranges - beyond, beyond), Theme::WHITE);
    let half = BAND_PX / 2.0;
    let flaps = (speeds.stall_flaps_kt..=speeds.full_flaps_kt).contains(&kt);
    for (from, white) in [
        (ranges, flaps),
        (ranges + half, flaps && kt < speeds.stall_clean_kt),
    ] {
        let across = if white { OVER_WHITE } else { OVER_COLOUR };
        c.fill(part(from, half), across);
    }
}

/// The coloured ranges: from, to, colour, and whether it is only half as wide.
fn bands(speeds: &SpeedMarks) -> [(f64, f64, Rgba8, bool); 5] {
    let red = (0.0, speeds.stall_flaps_kt, Theme::RED, false);
    let white = (
        speeds.stall_flaps_kt,
        speeds.full_flaps_kt,
        Theme::WHITE,
        false,
    );
    let green = (
        speeds.stall_clean_kt,
        speeds.full_flaps_kt,
        Theme::GREEN,
        true,
    );
    let clean = (
        speeds.full_flaps_kt,
        speeds.rough_air_kt,
        Theme::GREEN,
        false,
    );
    let yellow = (
        speeds.rough_air_kt,
        speeds.never_exceed_kt,
        Theme::YELLOW,
        false,
    );
    [red, white, green, clean, yellow]
}

/// The red range from a limit that thin air has lowered up to the never-exceed speed, with
/// a mark of its own there: their heights on `tape`.
fn lowered(c: &mut Canvas<'_>, tape: Rect, [limit_y, never_y]: [f32; 2]) {
    let edge = tape.right() - BAND_PX;
    c.fill(
        Rect::new(edge, never_y, BAND_PX, limit_y - never_y),
        Theme::RED,
    );
    c.fill(Rect::new(edge - 18.0, never_y - 2.0, 18.0, 4.0), Theme::RED);
}

/// The striped range above the never-exceed speed.
fn barber(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, limit_y: f32) {
    let tape = scene.at.airspeed;
    if limit_y <= tape.y {
        return;
    }
    let strip = Rect::new(
        tape.right() - BAND_PX,
        tape.y,
        BAND_PX,
        limit_y.min(tape.bottom()) - tape.y,
    );
    ui.canvas.clipped(strip, |c| {
        c.fill(strip, Theme::RED);
        let mut y = limit_y;
        while y > strip.y - 10.0 {
            let stripe = [
                pt(strip.x, y),
                pt(strip.right(), y - 9.0),
                pt(strip.right(), y - 16.0),
                pt(strip.x, y - 7.0),
            ];
            c.polygon(&stripe, Theme::WHITE);
            y -= 16.0;
        }
    });
}

fn trend(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, ias: f64) {
    let ahead = scene.suite.flight.airspeed_trend_kt();
    let ahead = scene.suite.aircraft.speed_unit.of_kt(ahead) as f32;
    if ias < ALIVE_KT || ahead.abs() < 1.0 {
        return;
    }
    let tape = scene.at.airspeed;
    let middle = scene.at.centre.y;
    let reach = (ahead * PX_PER_KT).clamp(-(tape.bottom() - middle), middle - tape.y);
    let bar = Rect::new(tape.right(), middle - reach.max(0.0), 5.0, reach.abs());
    ui.canvas.fill(bar, Theme::MAGENTA);
    // Its edge is open toward the scale.
    let edge = [
        pt(bar.x, bar.y),
        pt(bar.right(), bar.y),
        pt(bar.right(), bar.bottom()),
        pt(bar.x, bar.bottom()),
    ];
    ui.canvas.path(&edge, 1.0, Theme::WHITE);
}

/// The lettered flags of the reference speeds, each at its place on the scale.
fn flags(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, y: &impl Fn(f64) -> f32) {
    let tape = scene.at.airspeed;
    let suite = scene.suite;
    for flag in &suite.aircraft.flags {
        let at = y(flag.kt);
        if at < tape.y || at > tape.bottom() {
            continue;
        }
        lettered(ui, pt(tape.right() + 4.5, at), FRAC_PI_2, flag.letter);
    }
}

/// The flag of a reference speed, whose `tip` touches the scale and which lies from there in
/// the direction `away`, radians clockwise from up. Its letter stays upright.
pub(super) fn lettered(ui: &mut Ui<'_, '_, Act>, tip: Point, away: f32, letter: char) {
    ui.canvas.placed(tip, away, |c| {
        let body = [
            pt(0.0, 0.0),
            pt(-6.0, -6.0),
            pt(-6.0, -18.0),
            pt(6.0, -18.0),
            pt(6.0, -6.0),
        ];
        c.polygon(&body, Theme::BLACK);
    });
    let style = flight(FlightCaps::UNIT, Theme::CYAN);
    ui.canvas
        .text(polar(tip, 11.0, away), style, &letter.to_string());
}

/// The reference speeds with their values, the fastest first, while there is no airspeed
/// to show them beside.
fn listed(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let tape = scene.at.airspeed;
    let unit = scene.suite.aircraft.speed_unit;
    let mut flags: Vec<_> = scene.suite.aircraft.flags.iter().collect();
    flags.sort_by(|a, b| b.kt.total_cmp(&a.kt));
    let first = tape.bottom() - (flags.len() as f32 - 0.5) * LISTED_PX - 3.0;
    for (index, flag) in flags.into_iter().enumerate() {
        let y = first + index as f32 * LISTED_PX;
        let style = flight(FlightCaps::LABEL, Theme::CYAN).right();
        let right = tape.right() - 34.0;
        ui.canvas
            .text(pt(right, y), style, &format!("{:.0}", unit.of_kt(flag.kt)));
        lettered(ui, pt(right + 3.0, y), FRAC_PI_2, flag.letter);
    }
}

/// The airspeed the director holds, knots.
pub(super) fn held_kt(suite: &Suite) -> Option<f64> {
    let afcs = &suite.afcs;
    let holds = afcs.director && matches!(afcs.vertical, Vertical::Airspeed | Vertical::Glide);
    holds.then_some(afcs.reference.ias_kt)
}

/// The airspeed the director holds: a bug on the scale, and its figure above.
fn reference(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, y: &impl Fn(f64) -> f32) {
    let tape = scene.at.airspeed;
    if let Some(held) = held_kt(scene.suite) {
        let at = y(held).clamp(tape.y, tape.bottom());
        let edge = tape.right();
        let bug = [
            pt(edge - 8.0, at),
            pt(edge, at - 7.0),
            pt(edge, at - 14.0),
            pt(edge + 6.0, at - 14.0),
            pt(edge + 6.0, at + 14.0),
            pt(edge, at + 14.0),
            pt(edge, at + 7.0),
        ];
        ui.canvas.polygon(&bug, Theme::CYAN);
        held_figure(ui, scene, tape, held);
    }
}
pub(super) fn held_figure(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, tape: Rect, held: f64) {
    let above = Rect::new(tape.x, tape.y - 50.0, 84.0, 18.0);
    ui.canvas.rounded(above, 4.0, Some(PLATE), None);
    let unit = scene.suite.aircraft.speed_unit;
    let text = format!("{:.0}", unit.of_kt(held));
    let style = flight(FlightCaps::MARK, Theme::CYAN).of(GroupId::ApTargets);
    let runs = [
        (style, text.as_str()),
        (flight(FlightCaps::FINE, Theme::CYAN), unit.label()),
    ];
    ui.canvas.runs(
        pt(above.right() - 5.0, above.centre().y),
        Align::Right,
        &runs,
    );
}

fn pointer(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, ias: f64, limit: f64) {
    let tape = scene.at.airspeed;
    let middle = scene.at.centre.y;
    let (left, right) = (tape.x + 8.5, tape.right() - 16.0);
    let split = right - 20.0;
    let ahead = ias + scene.suite.flight.airspeed_trend_kt();
    let (ground, colour) = if ias >= limit {
        (Theme::RED, Theme::WHITE)
    } else if ahead > limit {
        (Theme::BLACK, Theme::YELLOW)
    } else {
        (Theme::BLACK, Theme::WHITE)
    };
    let body = corners::outline(&[
        (pt(left, middle - 17.5), ROUND),
        (pt(split, middle - 17.5), SHARP),
        (pt(split, middle - 35.0), ROUND),
        (pt(right, middle - 35.0), ROUND),
        (pt(right, middle - 7.0), SHARP),
        (pt(tape.right() - 7.5, middle), SHARP),
        (pt(right, middle + 7.0), SHARP),
        (pt(right, middle + 35.0), ROUND),
        (pt(split, middle + 35.0), ROUND),
        (pt(split, middle + 17.5), SHARP),
        (pt(left, middle + 17.5), ROUND),
    ]);
    ui.canvas.edged_polygon(&body, ground, 1.0, PLATE_EDGE);
    let style = flight(FlightCaps::READOUT, colour).of(GroupId::Air);
    let tail = Window {
        at: Rect::new(split + 1.5, middle - 34.5, right - split - 1.5, 69.0),
        ground,
        shade_px: 14.0,
    };
    if ias < ALIVE_KT {
        let dashes = flight(FlightCaps::READOUT, colour);
        ui.canvas.text(pt(tape.x + 46.0, middle), dashes, "--");
        return;
    }
    let head = Rect::new(left, middle - 17.0, split + 1.0 - left, 34.0);
    let shown = scene.suite.aircraft.speed_unit.of_kt(ias);
    drum::units(ui.canvas, head, &tail, style, shown);
}

/// A small readout with its unit, above or below a tape.
fn readout(
    ui: &mut Ui<'_, '_, Act>,
    (plate, joined): (Rect, bool),
    name: &str,
    value: Option<String>,
    colour: Rgba8,
) {
    let Some(value) = value else {
        return crossed(ui, plate, (name, FlightCaps::MARK));
    };
    if joined {
        end_plate(ui, plate, name == "TAS");
    } else {
        ui.canvas.rounded(plate, framed::CORNER, Some(PLATE), None);
    }
    let y = plate.centre().y;
    ui.canvas.text(
        pt(plate.x + 3.0, y),
        flight(FlightCaps::LABEL, Theme::LABEL).left(),
        name,
    );
    let style = flight(FlightCaps::VALUE, colour).of(GroupId::Air);
    ui.canvas.runs(
        pt(plate.right() - 4.0, y),
        Align::Right,
        &[(style, &value), (unit(colour), "KT")],
    );
}

/// The flat plate at the end of a tape, `above` it or below: rounded where it ends and square
/// where the tape begins.
fn end_plate(ui: &mut Ui<'_, '_, Act>, plate: Rect, above: bool) {
    let corner = framed::CORNER;
    let top = if above { plate.y } else { plate.y - corner };
    let whole = Rect::new(plate.x, top, plate.w, plate.h + corner);
    ui.canvas
        .clipped(plate, |c| c.rounded(whole, corner, Some(PLATE), None));
}

/// Crosses out a tape that has no data, with what is lost lettered down it, a word a column.
/// Its marks, which `marks` draws, stay.
pub(super) fn failed(
    ui: &mut Ui<'_, '_, Act>,
    tape: Rect,
    words: [&str; 2],
    marks: impl FnOnce(&mut Canvas<'_>),
) {
    ui.canvas.layer(LayerId::Failure);
    ui.canvas.lost(tape, Lost::INSTRUMENT, marks);
    let centre = tape.centre();
    let style = flight(FlightCaps::VALUE, Theme::YELLOW);
    for (word, x) in words.into_iter().zip([-16.0_f32, 16.0]) {
        let first = centre.y + 8.0 - (word.len() as f32 - 1.0) / 2.0 * LETTER_PX;
        for (index, letter) in (0_u8..).zip(word.chars()) {
            let at = pt(centre.x + x, first + f32::from(index) * LETTER_PX);
            ui.canvas.text(at, style, letter.encode_utf8(&mut [0; 4]));
        }
    }
    ui.canvas.layer(LayerId::Annunciation);
}

/// The marks of the tape from its middle up, as they rest without an airspeed.
fn resting(c: &mut Canvas<'_>, tape: Rect, middle: f32) {
    let steps = (middle - tape.y) / (5.0 * PX_PER_KT);
    for step in 0..=steps as u8 {
        let long = if step % 2 == 0 { 16.0 } else { 13.0 };
        let y = middle - f32::from(step) * 5.0 * PX_PER_KT;
        let mark = Rect::new(tape.right() - long, y - MARK_PX / 2.0, long, MARK_PX);
        c.fill(mark, Theme::WHITE);
    }
}

/// Crosses out `area`, with the name of what is lost across it.
pub(super) fn crossed(ui: &mut Ui<'_, '_, Act>, area: Rect, (name, size): (&str, f32)) {
    ui.canvas.layer(LayerId::Failure);
    ui.canvas.lost(area, Lost::INSTRUMENT, |_| {});
    let style = flight(size, Theme::YELLOW);
    ui.lines(area, name, style);
    ui.canvas.layer(LayerId::Annunciation);
}

/// Whether a caution that flashes until something changes is lit.
pub(super) fn lit(now_s: f64, left_s: f64) -> bool {
    left_s <= 0.0 || flash(now_s * 2.0)
}
