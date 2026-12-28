//! The state of the battery (sec. 2.1.7).

use sim_glass::{Canvas, Rect, Rgba8, Theme, pt};
use sim3x_standby::BatteryView;

use crate::faces::bold;

use super::{EDGE, boxed};

/// The box over the airspeed.
const BOX: Rect = Rect::new(0.0, 0.0, 132.0, 34.0);
/// The battery in it, the sign at its end, and its cells.
const BATTERY: Rect = Rect::new(75.0, 8.0, 44.0, 19.0);
const POLE: Rect = Rect::new(120.0, 13.0, 3.0, 9.0);
const CELLS: u8 = 5;
const CELL: [f32; 3] = [78.0, 6.0, 8.0];
/// The sign that it is being charged.
const BOLT: [[f32; 2]; 6] = [
    [101.0, 3.0],
    [88.0, 19.0],
    [96.0, 19.0],
    [92.0, 32.0],
    [106.0, 15.0],
    [98.0, 15.0],
];

/// How much is in it: the time for which it still lasts if that is known, and otherwise its charge.
pub(super) fn draw(canvas: &mut Canvas<'_>, battery: &BatteryView) {
    boxed(canvas, BOX);
    let says = match battery.left_s {
        Some(left_s) => {
            let minutes = (left_s / 60.0) as u32;
            format!("{}:{:02}", minutes / 60, minutes % 60)
        }
        None => format!("{:.0}%", (battery.charge * 100.0).floor()),
    };
    canvas.text(pt(38.0, 17.5), bold(13.0, Theme::WHITE), &says);
    canvas.frame(BATTERY, 2.0, EDGE);
    canvas.fill(POLE, EDGE);
    let colour = colour(battery.charge);
    let [first, wide, apart] = CELL;
    let full = (battery.charge * f64::from(CELLS)).ceil() as u8;
    for nth in 0..full.min(CELLS) {
        let x = first + f32::from(nth) * apart;
        canvas.fill(Rect::new(x, BATTERY.y + 4.0, wide, BATTERY.h - 8.0), colour);
    }
    if battery.is_charging {
        let bolt = BOLT.map(|[x, y]| pt(x, y));
        canvas.edged_polygon(&bolt, Theme::YELLOW, 1.5, Theme::BLACK);
    }
}

/// Green down to 41 per cent, yellow to 21, and red below that.
fn colour(charge: f64) -> Rgba8 {
    if charge > 0.4 {
        Theme::GREEN
    } else if charge > 0.2 {
        Theme::YELLOW
    } else {
        Theme::RED
    }
}
