//! The vertical speed, at the right edge of the altitude (sec. 2.1.6).

use sim_glass::{Canvas, Rect, Theme, pt};
use sim3x_standby::AirView;

use crate::faces::bold;

use super::{ALTITUDE, CENTRE, DULL, marks};

/// Pixels that a foot a minute takes.
const PX_PER_FPM: f32 = 0.14;
/// The end of the scale, feet a minute. No figure shows more of it.
const END_FPM: f32 = 1_300.0;
/// The arrow: how long it is, and half its height.
const ARROW: [f32; 2] = [13.0, 12.0];

/// The scale, which stands still, and the arrow on it. A climb faster than the scale has it at the
/// end.
pub(super) fn draw(canvas: &mut Canvas<'_>, air: &AirView) {
    let edge = ALTITUDE.right();
    let y = |fpm: f32| CENTRE.y - fpm * PX_PER_FPM;
    let every = marks(100.0, None).between(-END_FPM, END_FPM);
    for fpm in every.into_iter().flatten() {
        let is_long = fpm % 500.0 == 0.0;
        let long = if is_long { 14.0 } else { 8.0 };
        canvas.fill(Rect::new(edge - long, y(fpm) - 1.5, long, 3.0), DULL);
        if is_long && fpm != 0.0 {
            let at = pt(edge - 17.0, y(fpm));
            let figure = format!("{:.0}", fpm.abs() / 100.0);
            canvas.text(at, bold(13.0, DULL).right(), &figure);
        }
    }
    let at = y((air.vertical_fpm as f32).clamp(-END_FPM, END_FPM));
    let bar = Rect::new(edge - 10.0, at.min(CENTRE.y), 7.0, (at - CENTRE.y).abs());
    canvas.fill(bar, Theme::MAGENTA);
    let [long, half] = ARROW;
    let arrow = [
        pt(edge, at),
        pt(edge - long, at - half),
        pt(edge - long, at + half),
    ];
    canvas.edged_polygon(&arrow, Theme::WHITE, 2.0, Theme::BLACK);
}
