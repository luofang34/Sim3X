//! What is seen of the sky and the ground, and the scales of pitch and bank (sec. 2.1.2). The arc of
//! the bank turns with the horizon and its pointer stands still, which is one of the two ways of
//! sec. 2.1.2.1. Which one an aircraft has is assumed.

use glass_instruments::Tick;
use sim_glass::{Canvas, Rect, Rgba8, Theme, pt};
use sim3x_standby::Attitude;

use crate::faces::bold;

use super::{CENTRE, marks};

/// Pixels that a degree of pitch takes.
const PX_PER_DEG: f32 = 7.4;
/// Farther than any corner of the screen is from the horizon while the nose points straight up.
const FAR: f32 = 1100.0;
/// How far from the horizon its colours change.
const SHADED: f32 = 240.0;
/// Where the marks of the pitch begin to fade, and where nothing of them is left.
const FADES: [f32; 2] = [96.0, 144.0];
/// The arc of the bank, and how wide its lines are.
const RADIUS: f32 = 172.0;
const WIDE: f32 = 3.5;
/// The triangles at the arc: how high they are, and half their width.
const TRIANGLE: [f32; 2] = [20.0, 12.0];
/// How far above the middle the two lines about the alignment stand, and how high they are.
const WORDS: [[f32; 2]; 2] = [[112.0, 26.0], [72.0, 20.0]];
/// The same of the word while the attitude can be used already, and the plate behind it.
const WORD: [f32; 2] = [106.0, 22.0];
const PLATE: ([f32; 2], Rgba8) = ([188.0, 36.0], Rgba8::rgb(52, 82, 170));

/// The colours of the sky from above down to the horizon, and of the ground from there down.
pub(super) struct Look {
    sky: [Rgba8; 2],
    ground: [Rgba8; 2],
}

/// Those between the tapes.
pub(super) const BRIGHT: Look = Look {
    sky: [Rgba8::rgb(73, 99, 174), Rgba8::rgb(104, 127, 190)],
    ground: [Rgba8::rgb(160, 96, 36), Rgba8::rgb(113, 72, 28)],
};
/// Those behind the tapes.
pub(super) const DARK: Look = Look {
    sky: [Rgba8::rgb(47, 71, 157), Rgba8::rgb(65, 88, 164)],
    ground: [Rgba8::rgb(107, 66, 25), Rgba8::rgb(85, 55, 19)],
};

/// The angle by which the horizon is turned, clockwise: against the bank.
fn turned(attitude: &Attitude) -> f32 {
    (-attitude.roll_deg as f32).to_radians()
}

/// The sky, the ground and the horizon between them in `part` of the screen.
pub(super) fn outside(canvas: &mut Canvas<'_>, part: Rect, attitude: &Attitude, look: &Look) {
    let level = attitude.pitch_deg as f32 * PX_PER_DEG;
    let band = |from: f32, high: f32| Rect::new(-FAR, level + from, 2.0 * FAR, high);
    let ([high, low], [near, deep]) = (look.sky, look.ground);
    canvas.clipped(part, |canvas| {
        canvas.placed(CENTRE, turned(attitude), |canvas| {
            canvas.fill(band(-2.0 * FAR, 2.0 * FAR - SHADED), high);
            canvas.shade(band(-SHADED, SHADED), high, low);
            canvas.shade(band(0.0, SHADED), near, deep);
            canvas.fill(band(SHADED, 2.0 * FAR - SHADED), deep);
            canvas.fill(band(-1.5, 3.0), Theme::WHITE);
        });
    });
}

/// The scales of pitch and bank.
pub(super) fn scales(canvas: &mut Canvas<'_>, attitude: &Attitude) {
    canvas.placed(CENTRE, turned(attitude), |canvas| {
        pitch(canvas, attitude.pitch_deg as f32);
        bank(canvas);
    });
    triangle(canvas, CENTRE.x, CENTRE.y - RADIUS, 1.0);
}

/// The marks of the pitch, round the origin.
fn pitch(canvas: &mut Canvas<'_>, pitch: f32) {
    let [fades, gone] = FADES;
    let reach = gone / PX_PER_DEG;
    let ends = [(pitch - reach).max(-90.0), (pitch + reach).min(90.0)];
    let every = marks(2.5, None).between(ends[0], ends[1]);
    for value in every.into_iter().flatten().filter(|value| *value != 0.0) {
        let y = (pitch - value) * PX_PER_DEG;
        let left = ((gone - y.abs()) / (gone - fades)).clamp(0.0, 1.0);
        let colour = Theme::with_alpha(Theme::WHITE, (left * 255.0) as u8);
        let (half, wide) = if value % 10.0 == 0.0 {
            (52.0, 4.0)
        } else if value % 5.0 == 0.0 {
            (34.6, 4.0)
        } else {
            (17.6, 2.5)
        };
        canvas.fill(Rect::centred(pt(0.0, y), 2.0 * half, wide), colour);
        if value % 10.0 == 0.0 {
            let figure = format!("{:.0}", value.abs());
            for x in [-84.0, 84.0] {
                canvas.text(pt(x, y), bold(19.0, colour), &figure);
            }
        }
    }
}

/// The arc of the bank with its marks and its zero, round the origin.
fn bank(canvas: &mut Canvas<'_>) {
    let origin = pt(0.0, 0.0);
    let ends = [-60.0_f32, 120.0].map(f32::to_radians);
    canvas.arc(origin, RADIUS, ends, WIDE, Theme::WHITE);
    for (deg, long) in [
        (10.0, 10.0),
        (20.0, 10.0),
        (30.0, 21.0),
        (45.0, 10.0),
        (60.0, 21.0),
    ] {
        let tick = Tick {
            from: RADIUS,
            to: RADIUS + long,
            width: WIDE,
            colour: Theme::WHITE,
        };
        tick.draw(canvas, origin, deg);
        tick.draw(canvas, origin, -deg);
    }
    triangle(canvas, 0.0, -RADIUS, -1.0);
}

/// A white triangle with its tip at the height `tip`, from where it goes `down`, or up with -1.
fn triangle(canvas: &mut Canvas<'_>, x: f32, tip: f32, down: f32) {
    let [high, half] = TRIANGLE;
    let foot = tip + high * down;
    let corners = [pt(x, tip), pt(x - half, foot), pt(x + half, foot)];
    canvas.polygon(&corners, Theme::WHITE);
}

/// The words while there is no attitude yet (sec. 1.3).
pub(super) fn levelling(canvas: &mut Canvas<'_>) {
    for ([up, size], words) in WORDS.into_iter().zip(["ALIGNING", "KEEP WINGS LEVEL"]) {
        let at = pt(CENTRE.x, CENTRE.y - up);
        canvas.text(at, bold(size, Theme::YELLOW), words);
    }
}

/// The word while the attitude is not within its limits yet.
pub(super) fn settling(canvas: &mut Canvas<'_>) {
    let ([up, size], ([wide, high], plate)) = (WORD, PLATE);
    let at = pt(CENTRE.x, CENTRE.y - up);
    canvas.fill(Rect::centred(at, wide, high), plate);
    canvas.text(at, bold(size, Theme::YELLOW), "ALIGNING");
}
