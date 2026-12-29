//! The windows of the radio for speech.

use sim_glass::{Canvas, Rect};
use sim3x_lines::ComChannel;
use sim3x_second_radio::{ComView, Ink, LABEL, Layout, Lit, Look, Text};

use super::{ACTIVE, SIGNS, STANDBY, cross, frequency, rect, sign, title, volume, window};

pub(super) fn draw(canvas: &mut Canvas<'_>, layout: &Layout, com: &ComView) {
    let (active, standby) = (rect(layout.com_active), rect(layout.com_standby));
    let place = (active, Look::Plain);
    title(canvas, place, "COM");
    for (row, shown) in [(1, com.traffic), (2, com.squelch)] {
        if let Some(shown) = shown {
            sign(canvas, place, row, shown);
        }
    }
    let name = com.name.map(|value| Lit {
        value,
        ink: Ink::White,
    });
    shown(canvas, active, ACTIVE, (com.active, name));
    if let Some(turned) = com.volume {
        // That it takes the place of the standby is assumed, as for the other volume.
        volume(canvas, standby, turned);
    } else {
        let place = (standby, com.standby.look);
        window(canvas, standby, com.standby.look);
        title(canvas, place, "STBY");
        if let Some(monitor) = com.monitor {
            sign(canvas, place, 1, monitor);
        }
        let waiting = (com.standby.channel, com.standby.name);
        shown(canvas, standby, STANDBY, waiting);
    }
    if let Some(ink) = com.cross {
        let both = Rect::new(active.x, active.y, active.w, standby.bottom() - active.y);
        cross(canvas, both, ink);
    }
}

fn shown(
    canvas: &mut Canvas<'_>,
    window: Rect,
    size: f32,
    (channel, name): (Lit<ComChannel>, Option<Lit<Text<LABEL>>>),
) {
    let value = channel.value.to_string();
    let channel = Lit {
        value: value.as_str(),
        ink: channel.ink,
    };
    frequency(
        canvas,
        window,
        window.w - SIGNS - 6.0,
        size,
        (channel, name),
    );
}
