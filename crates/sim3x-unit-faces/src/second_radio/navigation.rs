//! The windows of the receiver for navigation.

use sim_glass::{Canvas, PageCaps, Rect, pt};
use sim3x_second_radio::{Bearing, IdentSign, Lower, NavView};

use super::{ACTIVE, STANDBY, colour, cross, needle, volume, window};
use crate::faces::bold;

/// The strip with the sign of the Morse code, and the one with the bearing at the other side.
const SIGN: f32 = 26.0;
const BESIDE: f32 = 62.0;
/// The strip of the needle between both windows. How it finds room there is assumed: the guide
/// has no figure of that.
const BETWEEN: f32 = 16.0;

pub(super) fn draw(canvas: &mut Canvas<'_>, [mut active, lower]: [Rect; 2], nav: &NavView) {
    if let Some(pointer) = nav.between.and_then(|needle| needle.pointer) {
        active.h -= BETWEEN;
        let strip = Rect::new(active.x, active.bottom(), active.w, BETWEEN);
        needle::scale(canvas, strip, pointer);
    }
    if let Some(sign) = nav.ident_sign {
        ident_sign(canvas, active, sign);
    }
    let room = active.w - SIGN - BESIDE;
    let from = active.x + SIGN;
    canvas.text_fitted(
        pt(from + room / 2.0, active.y + active.h * 0.38),
        bold(ACTIVE, colour(nav.active.ink)),
        room - 6.0,
        &nav.active.value.to_string(),
    );
    if let Some(name) = nav.name {
        // Beneath the frequency, at its right.
        let at = pt(from + room - 3.0, active.bottom() - 11.0);
        let style = bold(PageCaps::LABEL, colour(name.ink)).right();
        canvas.text_fitted(at, style, room - 6.0, name.value.as_str());
    }
    let right = active.right() - 4.0;
    if let Some(shown) = nav.bearing {
        bearing(canvas, right, active.y + 18.0, shown);
    }
    if let Some(distance) = nav.distance {
        let style = bold(PageCaps::LABEL, colour(distance.ink)).right();
        let miles = format!("{:.1} NM", distance.value.get());
        canvas.text_fitted(
            pt(right, active.bottom() - 11.0),
            style,
            BESIDE - 4.0,
            &miles,
        );
    }
    below(canvas, lower, &nav.lower);
    if let Some(ink) = nav.cross {
        let both = Rect::new(active.x, active.y, active.w, lower.bottom() - active.y);
        cross(canvas, both, ink);
    }
}

fn below(canvas: &mut Canvas<'_>, place: Rect, lower: &Lower) {
    match *lower {
        Lower::Standby {
            window: standby,
            radial,
        } => {
            window(canvas, place, standby.look);
            let room = place.w - SIGN - BESIDE;
            canvas.text_fitted(
                pt(place.x + SIGN + room / 2.0, place.centre().y),
                bold(STANDBY, colour(standby.channel.ink)),
                room - 6.0,
                &standby.channel.value.to_string(),
            );
            if let Some(radial) = radial {
                bearing(canvas, place.right() - 4.0, place.centre().y, radial);
            }
        }
        Lower::Volume(turned) => volume(canvas, place, turned),
        Lower::Cdi(view) => needle::draw(canvas, place, &view),
        // What stands in it comes with the timer.
        Lower::Timer(look) => window(canvas, place, look),
    }
}

/// The letters of the sign for the Morse code, struck through where it is not to be had.
fn ident_sign(canvas: &mut Canvas<'_>, window: Rect, sign: IdentSign) {
    let at = pt(window.x + SIGN / 2.0 + 2.0, window.y + window.h * 0.38);
    let colour = colour(sign.ink);
    let style = bold(PageCaps::SMALL, colour);
    canvas.text(at, style, sign.letters);
    if sign.is_struck {
        let half = canvas.width(style, sign.letters) / 2.0 + 2.0;
        canvas.line(pt(at.x - half, at.y), pt(at.x + half, at.y), 2.0, colour);
    }
}

/// A direction with its mark, which ends at `right`.
fn bearing(canvas: &mut Canvas<'_>, right: f32, y: f32, shown: Bearing) {
    let colour = colour(shown.ink);
    let mark = bold(PageCaps::UNIT, colour).right();
    canvas.text(pt(right, y), mark, shown.mark);
    let beside = right - canvas.width(mark, shown.mark) - 4.0;
    let degrees = shown.degrees.map(|degrees| format!("{degrees:03}"));
    let number = degrees.as_deref().unwrap_or("---");
    let style = bold(PageCaps::ROW, colour).right();
    // The sign for degrees: a ring as large as a small letter.
    canvas.ring(pt(beside - 3.0, y - 4.5), 2.0, 1.2, colour);
    canvas.text_fitted(pt(beside - 7.0, y), style, BESIDE - 24.0, number);
}
