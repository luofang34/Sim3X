//! The windows of the receiver for navigation, laid out as the figures of 190-02766-02, "NAV
//! Status Indications" and "Monitor a NAV Frequency" have them.

use sim_glass::{Canvas, PageCaps, Point, Rect, pt};
use sim3x_lines::NavChannel;
use sim3x_second_radio::{Bearing, IdentSign, LABEL, Lit, Look, Lower, NavView, Text};

use super::{
    ACTIVE, STANDBY, colour, cross, frequency, needle, on, row, timer, title, volume, window,
};
use crate::faces::bold;

/// The strip at the left with what is said of the station.
const BESIDE: f32 = 66.0;
/// The strip of the needle between both windows, which share what is left. How it finds room
/// there is assumed: the guide has no figure of that.
const BETWEEN: f32 = 15.0;

pub(super) fn draw(canvas: &mut Canvas<'_>, [mut active, mut lower]: [Rect; 2], nav: &NavView) {
    let both = Rect::new(active.x, active.y, active.w, lower.bottom() - active.y);
    if let Some(pointer) = nav.between.and_then(|needle| needle.pointer) {
        let each = (both.h - BETWEEN) / 2.0;
        active.h = each;
        lower = Rect::new(lower.x, lower.bottom() - each, lower.w, each);
        let strip = Rect::new(active.x, active.bottom(), active.w, BETWEEN);
        needle::scale(canvas, strip, pointer);
    }
    let place = (active, Look::Plain);
    let beside = title(canvas, place, "NAV");
    if let Some(sign) = nav.ident_sign {
        ident_sign(canvas, pt(beside + 5.0, row(active, 0)), sign);
    }
    if let Some(shown) = nav.bearing {
        bearing(canvas, place, shown);
    }
    if let Some(distance) = nav.distance {
        let style = bold(PageCaps::SMALL, colour(distance.ink)).right();
        let miles = format!(
            "{:.1} {}",
            distance.value.number,
            distance.value.unit.sign()
        );
        let at = pt(active.x + BESIDE, row(active, 2));
        canvas.text_fitted(at, style, BESIDE - 6.0, &miles);
    }
    shown(canvas, active, ACTIVE, (nav.active, nav.name));
    below(canvas, lower, &nav.lower);
    if let Some(ink) = nav.cross {
        cross(canvas, both, ink);
    }
}

fn shown(
    canvas: &mut Canvas<'_>,
    window: Rect,
    size: f32,
    (channel, name): (Lit<NavChannel>, Option<Lit<Text<LABEL>>>),
) {
    let value = channel.value.to_string();
    let channel = Lit {
        value: value.as_str(),
        ink: channel.ink,
    };
    let room = window.w - BESIDE - 10.0;
    frequency(canvas, window, room, size, (channel, name));
}

fn below(canvas: &mut Canvas<'_>, place: Rect, lower: &Lower) {
    match *lower {
        Lower::Standby {
            window: standby,
            radial,
        } => {
            window(canvas, place, standby.look);
            title(canvas, (place, standby.look), "STBY");
            shown(canvas, place, STANDBY, (standby.channel, standby.name));
            if let Some(radial) = radial {
                bearing(canvas, (place, standby.look), radial);
            }
        }
        Lower::Volume(turned) => volume(canvas, place, turned),
        Lower::Cdi(view) => needle::draw(canvas, place, &view),
        Lower::Timer(view) => timer::draw(canvas, place, &view),
    }
}

/// The letters of the sign for the Morse code from `at` on, struck through where it is not to
/// be had.
fn ident_sign(canvas: &mut Canvas<'_>, at: Point, sign: IdentSign) {
    let colour = colour(sign.ink);
    let style = bold(PageCaps::SMALL, colour).left();
    canvas.text(at, style, sign.letters);
    if sign.is_struck {
        let right = at.x + canvas.width(style, sign.letters);
        canvas.line(pt(at.x - 2.0, at.y), pt(right + 2.0, at.y), 2.0, colour);
    }
}

/// A direction with its mark in the second row at the left of a window.
fn bearing(canvas: &mut Canvas<'_>, (window, look): (Rect, Look), shown: Bearing) {
    let (right, y) = (window.x + BESIDE, row(window, 1));
    let colour = on(look, colour(shown.ink));
    let mark = bold(PageCaps::UNIT, colour).right();
    canvas.text(pt(right, y), mark, shown.mark);
    let beside = right - canvas.width(mark, shown.mark) - 4.0;
    let degrees = shown.degrees.map(|degrees| format!("{degrees:03}"));
    let number = degrees.as_deref().unwrap_or("---");
    let style = bold(PageCaps::LABEL, colour).right();
    // The sign for degrees: a ring as large as a small letter.
    canvas.ring(pt(beside - 3.0, y - 4.0), 2.0, 1.2, colour);
    canvas.text_fitted(pt(beside - 7.0, y), style, 38.0, number);
}
