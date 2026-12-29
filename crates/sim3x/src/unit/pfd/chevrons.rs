//! Chevrons on the pitch scale that point back to the horizon.

use sim_glass::{Rect, Rgba8, Theme, Ui};

use super::super::act::Act;
use super::Scene;
use super::attitude::Horizon;

/// Pitches the red chevrons begin at, degrees: above the horizon and below it.
const RED: [f32; 2] = [50.0, -30.0];
/// Pitches the yellow ones of envelope protection begin at.
const YELLOW: [f32; 2] = [14.0, -10.0];
/// From one chevron to the next, degrees.
const APART: f32 = 10.0;
/// How much of that a red one takes and how much a yellow one.
const TALL: [f32; 2] = [10.0, 7.3];
/// Half its width at the tip, how much wider that becomes with each degree, and how wide its
/// strokes are, pixels.
const TIP_PX: f32 = 6.5;
const OPENS_PX: f32 = 1.95;
const STROKE_PX: f32 = 12.5;

/// The red chevrons, painted on the scale for good, and the yellow ones that show that
/// envelope protection pushes the nose back.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, horizon: &Horizon) {
    let round = Rect::centred(horizon.centre, 172.0, 172.0);
    let push = scene.suite.afcs.shown().protection.push.pitch;
    ui.canvas.clipped(round, |c| {
        let [red, yellow] = TALL;
        let mut row = |from: f32, count: u8, tall: f32, colour: Rgba8| {
            for index in 0..count {
                let tip = from + from.signum() * APART * f32::from(index);
                if (tip - horizon.pitch).abs() < 3.0 * APART {
                    chevron(c, horizon, [tip, tall], colour);
                }
            }
        };
        for from in RED {
            // On to straight up and straight down.
            row(from, ((90.0 - from.abs()) / APART) as u8, red, Theme::RED);
        }
        // The nose is pushed toward what lies between the limits.
        if let Some(toward) = push.map(|push| push.toward_deg) {
            let [up, down] = YELLOW;
            let low = f64::from(horizon.pitch) < toward;
            row(if low { down } else { up }, 2, yellow, Theme::YELLOW);
        }
    });
}

/// One chevron, its tip at the pitch `tip` and toward the horizon, `tall` degrees.
fn chevron(c: &mut sim_glass::Canvas<'_>, horizon: &Horizon, [tip, tall]: [f32; 2], colour: Rgba8) {
    let away = tip.signum();
    let open = tip + away * tall;
    let wide = TIP_PX + tall * OPENS_PX;
    let notch = tip + away * (STROKE_PX - TIP_PX) / OPENS_PX;
    for side in [-1.0_f32, 1.0] {
        let leg = [
            horizon.place(0.0, tip),
            horizon.place(side * TIP_PX, tip),
            horizon.place(side * wide, open),
            horizon.place(side * (wide - STROKE_PX), open),
            horizon.place(0.0, notch),
        ];
        c.polygon(&leg, colour);
    }
}
