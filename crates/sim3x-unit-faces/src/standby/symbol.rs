//! The symbol of the aircraft, the ball beneath it and the rate of the turn at the foot (sec. 2.1.2
//! and 2.1.4).

use sim_glass::{Canvas, Rect, Rgba8, Theme, pt};
use sim3x_standby::Attitude;

use super::{BETWEEN, CENTRE, SCREEN};

/// Its colours, of the parts in the light and of those in the shade.
const LIT: Rgba8 = Theme::YELLOW;
const SHADED: Rgba8 = Rgba8::rgb(125, 127, 64);
/// The ball: how far it is below the symbol while nothing pulls, its radius, and the most it goes to
/// a side.
const BALL: [f32; 3] = [191.0, 18.8, 90.0];
/// The posts at its sides: how far out they are, and how wide and high.
const POSTS: [f32; 3] = [24.6, 6.0, 44.8];
/// The height of the line on which the marks of the turn stand.
const TURN: f32 = 460.0;
/// Pixels that a degree a second takes, and that of a standard rate turn.
const PX_PER_DPS: f32 = 28.0;
const STANDARD_DPS: f32 = 3.0;

/// The symbol, which stands still.
pub(super) fn aircraft(canvas: &mut Canvas<'_>) {
    for side in [-1.0, 1.0] {
        let at = |x: f32, y: f32| pt(CENTRE.x + side * x, CENTRE.y + y);
        let bar = [
            at(164.0, -7.0),
            at(118.0, -7.0),
            at(111.0, -3.0),
            at(111.0, 3.0),
            at(118.0, 7.0),
            at(164.0, 7.0),
        ];
        canvas.edged_polygon(&bar, LIT, 2.5, Theme::BLACK);
        let shade = Rect::centred(at(140.0, 3.0), 45.0, 5.0);
        canvas.fill(shade, SHADED);
        for (colour, foot) in [(LIT, [101.4, 70.0]), (SHADED, [70.0, 41.0])] {
            let [outer, inner] = foot;
            let leg = [at(0.0, 0.0), at(outer, 49.4), at(inner, 49.4)];
            canvas.edged_polygon(&leg, colour, 2.5, Theme::BLACK);
        }
    }
}

/// The ball, which a pull to the right moves to the left. How far it goes is that of the display:
/// its own width for a tenth of g.
pub(super) fn slip(canvas: &mut Canvas<'_>, attitude: &Attitude) {
    let [below, radius, most] = BALL;
    let [out, wide, high] = POSTS;
    let y = CENTRE.y + below;
    let swing = -attitude.lateral_g as f32 * 10.0 * 2.0 * radius;
    let ball = pt(CENTRE.x + swing.clamp(-most, most), y);
    canvas.disc(ball, radius, Theme::WHITE);
    canvas.ring(ball, radius - 1.0, 2.0, Theme::BLACK);
    canvas.ring(ball, radius - 3.0, 2.0, Theme::LABEL);
    for side in [-1.0, 1.0] {
        let post = Rect::centred(pt(CENTRE.x + side * out, y), wide, high);
        canvas.fill(post, Theme::WHITE);
        canvas.frame(post, 1.5, Theme::BLACK);
    }
}

/// The rate of the turn, a bar that reaches the mark at its side in a standard rate turn.
pub(super) fn turn(canvas: &mut Canvas<'_>, attitude: &Attitude) {
    let line = Theme::with_alpha(Theme::BLACK, 150);
    let foot = SCREEN[1] as f32;
    canvas.fill(Rect::new(BETWEEN.x, TURN, BETWEEN.w, 2.0), line);
    let most = BETWEEN.w / 2.0;
    let reach = (attitude.turn_rate_dps as f32 * PX_PER_DPS).clamp(-most, most);
    let bar = Rect::new(
        CENTRE.x + reach.min(0.0),
        TURN + 3.0,
        reach.abs(),
        foot - TURN - 3.0,
    );
    if reach != 0.0 {
        canvas.fill(bar, Theme::MAGENTA);
    }
    for mark in [-STANDARD_DPS, 0.0, STANDARD_DPS] {
        let x = CENTRE.x + mark * PX_PER_DPS;
        canvas.fill(Rect::new(x - 1.0, TURN, 2.0, foot - TURN), line);
    }
}
