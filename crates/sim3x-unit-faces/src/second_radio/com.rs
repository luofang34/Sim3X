//! The windows of the radio for speech.

use sim_glass::{Canvas, PageCaps, Rect, pt};
use sim3x_second_radio::{ComView, Layout, Lit};

use super::{ACTIVE, SIGNS, STANDBY, colour, cross, rect, volume, window};
use crate::faces::bold;

pub(super) fn draw(canvas: &mut Canvas<'_>, layout: &Layout, com: &ComView) {
    let (active, standby) = (rect(layout.com_active), rect(layout.com_standby));
    let upper = [(com.traffic, 0.3), (com.squelch, 0.7)];
    for (sign, down) in upper {
        beside(canvas, active, down, sign);
    }
    frequency(canvas, active, ACTIVE, com.active);
    if let Some(turned) = com.volume {
        // That it takes the place of the standby is assumed, as for the other volume.
        volume(canvas, standby, turned);
    } else {
        window(canvas, standby, com.standby.look);
        beside(canvas, standby, 0.5, com.monitor);
        frequency(canvas, standby, STANDBY, com.standby.channel);
    }
    if let Some(ink) = com.cross {
        let both = Rect::new(active.x, active.y, active.w, standby.bottom() - active.y);
        cross(canvas, both, ink);
    }
}

/// A sign of the radio at the left of its window, `down` of its height below its top.
fn beside(canvas: &mut Canvas<'_>, window: Rect, down: f32, sign: Option<Lit<&str>>) {
    if let Some(sign) = sign {
        let at = pt(window.x + SIGNS / 2.0, window.y + window.h * down);
        let style = bold(PageCaps::SMALL, colour(sign.ink));
        canvas.text_fitted(at, style, SIGNS - 8.0, sign.value);
    }
}

fn frequency(
    canvas: &mut Canvas<'_>,
    window: Rect,
    size: f32,
    channel: Lit<impl std::fmt::Display>,
) {
    let room = window.w - SIGNS - 6.0;
    let at = pt(window.x + SIGNS + room / 2.0, window.centre().y);
    let style = bold(size, colour(channel.ink));
    canvas.text_fitted(at, style, room, &channel.value.to_string());
}
