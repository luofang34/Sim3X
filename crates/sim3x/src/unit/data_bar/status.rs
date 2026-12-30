//! The bar along the bottom.

use std::f32::consts::{PI, TAU};

use sim_glass::{Align, Canvas, LayerId, Lost, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::suite::radios::DeviceLink;
use sim3x_avionics::suite::settings::{DataField, FlightField};

use super::super::act::{Act, Popup};
use super::super::fields;
use super::super::style::{bold, duration, flash};

/// Height of the bar along the bottom with its two edges.
pub(crate) const STATUS_H: f32 = 22.0;
/// Its light edges and the lines between its fields.
const LINE: Rgba8 = Rgba8::rgb(127, 130, 131);
/// The pixel beside a line.
const BESIDE: Rgba8 = Rgba8::rgb(38, 42, 45);
/// Its ground under the upper edge, and at the foot.
const GROUND: [Rgba8; 2] = [Rgba8::rgb(71, 75, 78), Rgba8::rgb(37, 41, 44)];
/// The way to the messages while there are none: it can hardly be seen.
const NOTHING_TO_SAY: Rgba8 = Rgba8::rgb(79, 82, 85);
/// Widths of the timer, the air temperature, the time and the messages. Together they stand
/// in the middle of the bar.
const FIELDS_W: [f32; 4] = [109.0, 93.0, 138.0, 93.0];
/// From the line beside a field to its words.
const INSIDE: f32 = 6.3;
/// From the end of the bar to the words of a knob.
const MARGIN: f32 = 7.5;
/// Middle of the letters under the middle of the bar.
const LOWER: f32 = -0.3;

/// What the status bar says beside the knobs.
#[derive(Clone, Copy)]
pub(crate) struct Hints<'a> {
    pub(crate) left: [&'a str; 2],
    pub(crate) right: [&'a str; 2],
    /// The bar along the top has the button for emergencies.
    pub(crate) emergency_above: bool,
    pub(crate) now_s: f64,
}

/// The places of the timer, the air temperature, the time and the messages, each from the
/// line at its left to the line at its right.
fn places(bar: Rect) -> [Rect; 4] {
    let whole: f32 = FIELDS_W.iter().sum();
    let mut left = (bar.centre().x - whole / 2.0).floor();
    FIELDS_W.map(|wide| {
        let place = Rect::new(left, bar.y, wide, bar.h);
        left += wide;
        place
    })
}

/// Where `bar` has the way to the messages.
pub(crate) fn messages_field(bar: Rect) -> Rect {
    let [.., messages] = places(bar);
    messages
}

/// The bar along the bottom: what the knobs do, the timer, the air temperature, the time,
/// and the way to the messages when there are any.
pub(crate) fn status(ui: &mut Ui<'_, '_, Act>, suite: &Suite, area: Rect, hints: Hints<'_>) {
    ui.canvas.layer(LayerId::Background);
    ground(ui.canvas, area);
    ui.canvas.layer(LayerId::Annunciation);
    let y = area.centre().y + LOWER;
    knob_hint(ui.canvas, pt(area.x + MARGIN, y), Align::Left, hints.left);
    let right = pt(area.right() - MARGIN, y);
    knob_hint(ui.canvas, right, Align::Right, hints.right);

    let [timer, air, time, _] = places(area);
    let watch = suite.timers.user;
    let counting = if watch.running {
        Theme::CYAN
    } else {
        Theme::WHITE
    };
    field(
        ui.canvas,
        timer,
        "TMR",
        (&duration(watch.elapsed_s), counting),
    );
    ui.hit(timer.inset(-6.0), Act::Open(Popup::Timer));
    if suite.sensed.air.is_some_and(|air| air.oat_c.is_some()) {
        let shown = fields::value(suite, DataField::Flight(FlightField::AirTemperature));
        let value = format!("{}{}", shown.text, shown.unit);
        field(ui.canvas, air, "OAT", (&value, Theme::WHITE));
    } else {
        lost(ui, air, "OAT");
    }
    let clock = fields::clock(suite);
    let value = clock.to_the_second();
    field(ui.canvas, time, clock.label, (&value, Theme::WHITE));
    messages(ui, suite, messages_field(area), hints);
    let mut paired = suite.radios.wireless.paired.iter();
    if suite.radios.wireless.on && paired.any(|device| device.link == DeviceLink::Connected) {
        link_sign(
            ui.canvas,
            pt(messages_field(area).right() + 14.0, area.centre().y),
        );
    }
}

/// The bar with what the knobs do and nothing else, the left one first.
pub(crate) fn hints_only(c: &mut Canvas<'_>, bar: Rect, [left, right]: [[&str; 2]; 2]) {
    edged(c, bar);
    let y = bar.centre().y + LOWER;
    knob_hint(c, pt(bar.x + MARGIN, y), Align::Left, left);
    knob_hint(c, pt(bar.right() - MARGIN, y), Align::Right, right);
}

/// The bar's shading, its edges and the lines between its fields.
fn ground(c: &mut Canvas<'_>, bar: Rect) {
    edged(c, bar);
    let places = places(bar);
    let ends = places.iter().map(|place| place.x);
    for x in ends.chain([messages_field(bar).right()]) {
        let upright = |x: f32, wide: f32| Rect::new(x, bar.y + 1.0, wide, bar.h - 2.0);
        c.fill(upright(x - 1.0, 3.0), BESIDE);
        c.fill(upright(x, 1.0), LINE);
    }
}

/// Its shading and its edges.
fn edged(c: &mut Canvas<'_>, bar: Rect) {
    let [top, foot] = GROUND;
    c.shade(bar, top, foot);
    let row = |y: f32| Rect::new(bar.x, y, bar.w, 1.0);
    // What lies above ends a pixel before the edge.
    c.fill(row(bar.y - 1.0), Theme::DARK_SHADE);
    c.fill(row(bar.y), LINE);
    c.fill(row(bar.y + 1.0), BESIDE);
    c.fill(row(bar.bottom() - 1.0), LINE);
}

/// A field with its name at the left and what it says at the right.
fn field(c: &mut Canvas<'_>, place: Rect, name: &str, (value, colour): (&str, Rgba8)) {
    let y = place.centre().y + LOWER;
    let style = |colour| bold(PageCaps::SMALL, colour);
    c.text(pt(place.x + INSIDE, y), style(Theme::WHITE).left(), name);
    c.text(
        pt(place.right() + 1.0 - INSIDE, y),
        style(colour).right(),
        value,
    );
}

/// A field whose value is not known, crossed out behind its name.
fn lost(ui: &mut Ui<'_, '_, Act>, place: Rect, name: &str) {
    let inside = Rect::new(place.x + 2.0, place.y + 2.0, place.w - 3.0, place.h - 3.0);
    ui.canvas.layer(LayerId::Failure);
    ui.canvas.lost(inside, Lost::ON_GROUND, |_| {});
    let at = pt(inside.centre().x, place.centre().y + LOWER);
    ui.canvas
        .text(at, bold(PageCaps::SMALL, Theme::WHITE), name);
    ui.canvas.layer(LayerId::Annunciation);
}

/// The way to the messages: a plate that flashes while there is one to read. A glide takes
/// its place until then.
fn messages(ui: &mut Ui<'_, '_, Act>, suite: &Suite, place: Rect, hints: Hints<'_>) {
    let messages = &suite.alerts.messages;
    let unseen = messages.iter().any(|message| !message.seen);
    let plate = Rect::new(place.x + 2.0, place.y + 2.0, place.w - 3.0, place.h - 3.0);
    let at = pt(place.centre().x, place.centre().y + LOWER);
    let style = |colour| bold(PageCaps::SMALL, colour);
    if suite.emergency_glide.active.is_some() && !unseen && !hints.emergency_above {
        ui.canvas.fill(plate, Theme::YELLOW);
        ui.canvas.text(at, style(Theme::BLACK), "Glide");
        ui.hit(place.inset(-6.0), Act::Open(Popup::Emergency));
        return;
    }
    let colour = if messages.is_empty() {
        NOTHING_TO_SAY
    } else if unseen && flash(hints.now_s) {
        ui.canvas.fill(plate, Theme::YELLOW);
        Theme::BLACK
    } else {
        Theme::YELLOW
    };
    ui.canvas.text(at, style(colour), "Messages");
    if !messages.is_empty() {
        ui.hit(place.inset(-6.0), Act::Open(Popup::Messages));
    }
}

/// The sign of a device that is connected without a wire.
fn link_sign(c: &mut Canvas<'_>, at: Point) {
    let plate = Rect::centred(at, 14.0, 18.0);
    let blue = Rgba8::rgb(38, 56, 148);
    c.rounded(plate, 7.0, Some(blue), Some((1.2, Theme::WHITE)));
    let source = pt(at.x, at.y + 4.0);
    c.disc(source, 1.4, Theme::WHITE);
    for radius in [4.5, 8.0] {
        c.arc(source, radius, [-PI / 5.0, TAU / 5.0], 1.4, Theme::WHITE);
    }
}

/// From the end of a word to the middle of the sign of the rings, and to the next word.
const SIGN: [f32; 2] = [11.2, 25.0];
/// Radius of the sign's ring to its outer edge.
const RING: f32 = 7.0;

/// What the two rings of a knob do, the inner one first. Rings that do the same are told
/// of once.
fn knob_hint(c: &mut Canvas<'_>, at: Point, align: Align, [inner, outer]: [&str; 2]) {
    let white = bold(PageCaps::SMALL, Theme::WHITE);
    if inner == outer {
        let style = match align {
            Align::Right => white.right(),
            _ => white.left(),
        };
        c.text(at, style, inner);
        return;
    }
    let [first, second] = [inner, outer].map(|word| c.width(white, word));
    let [middle, beyond] = SIGN;
    let sign = match (inner.is_empty(), outer.is_empty()) {
        (true, _) => [RING, beyond - middle + RING],
        (_, true) => [middle, middle + RING],
        _ => SIGN,
    };
    let [middle, sign_w] = sign;
    let start = match align {
        Align::Right => at.x - first - sign_w - second,
        _ => at.x,
    };
    c.text(pt(start, at.y), white.left(), inner);
    let after = start + first;
    rings(
        c,
        pt(after + middle, at.y - LOWER),
        [!inner.is_empty(), !outer.is_empty()],
    );
    c.text(pt(after + sign_w, at.y), white.left(), outer);
}

/// The sign between the words: the inner ring as a dot and the outer one round it, open to
/// the left, each with an arm to its own word.
fn rings(c: &mut Canvas<'_>, at: Point, [inner, outer]: [bool; 2]) {
    let arc = [-PI / 4.0, PI * 1.5];
    c.arc(at, RING - 0.9, arc, 1.8, Theme::CYAN);
    c.disc(at, 2.7, Theme::CYAN);
    let mut arm = |from: f32, to: f32| {
        let arm = Rect::new(at.x + from, at.y - 1.0, to - from, 2.0);
        c.fill(arm, Theme::CYAN);
    };
    if inner {
        arm(-9.5, 0.0);
    }
    if outer {
        arm(RING - 1.0, 11.0);
    }
}
