//! The slip ball and the lateral deviation beneath it.

use sim_glass::{LayerId, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::sensed::Attitude;
use sim3x_avionics::suite::nav::{SourceKind, ToFrom};

use super::super::act::Act;
use super::super::style::GROUND;
use super::Scene;

/// Pixels the ball moves for a tenth of a g.
const BALL_PX: f32 = 38.0;
/// From one dot of the lateral deviation to the next, pixels.
const DOT_PX: f32 = 40.0;

/// The plate the ball moves on.
pub(super) fn plate(scene: &Scene<'_>) -> Rect {
    let centre = scene.at.centre;
    Rect::centred(pt(centre.x, centre.y + 113.0), 160.0, 30.0)
}

/// Draws them.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    ui.canvas.layer(LayerId::Tapes);
    let centre = scene.at.centre;
    // Among round gauges the ball is part of that of the turn rate.
    if let Some(attitude) = scene
        .suite
        .sensed
        .attitude
        .filter(|_| !scene.round_gauges())
    {
        let plate = Rect::centred(pt(centre.x, centre.y + 113.0), 160.0, 30.0);
        ball(ui, &attitude, plate);
    }
    if scene.suite.settings.pfd.lateral_deviation && !super::unusual(scene.suite) {
        lateral(ui, scene);
    }
}

/// The ball in its tube on `plate`.
pub(super) fn ball(ui: &mut Ui<'_, '_, Act>, attitude: &Attitude, plate: Rect) {
    ui.canvas.rounded(plate, 5.0, Some(GROUND), None);
    // The ball swings away from the acceleration it feels.
    let reach = plate.w / 2.0 - 16.0;
    let swing = (-attitude.lateral_g as f32 * 10.0 * BALL_PX).clamp(-reach, reach);
    let centre = plate.centre();
    for side in [-15.0, 15.0] {
        let post = Rect::centred(pt(centre.x + side, centre.y), 5.5, plate.h);
        ui.canvas.fill(post, Theme::BLACK);
        ui.canvas.fill(post.inset(1.75), Theme::WHITE);
    }
    // Lighter toward its middle, as a ball is.
    for (radius, grey) in [(12.0, 196), (10.5, 210), (8.5, 224), (5.5, 238)] {
        let at = pt(centre.x + swing, centre.y);
        ui.canvas.disc(at, radius, Rgba8::rgb(grey, grey, grey));
    }
}

/// The course deviation again, where the eyes are.
fn lateral(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let cdi = &scene.suite.nav.cdi;
    let Some(right) = cdi.right else { return };
    let centre = pt(scene.at.centre.x, scene.at.centre.y + 144.6);
    let plate = Rect::centred(centre, 200.0, 20.0);
    ui.canvas.rounded(plate, 5.0, Some(GROUND), None);
    for dot in [-2.0_f32, -1.0, 1.0, 2.0] {
        let at = pt(centre.x + dot * DOT_PX, centre.y);
        ui.canvas.ring(at, 4.8, 1.2, Theme::WHITE);
    }
    let x = centre.x + (right as f32).clamp(-1.1, 1.1) * 2.0 * DOT_PX;
    let colour = if cdi.kind == SourceKind::Gps {
        Theme::MAGENTA
    } else {
        Theme::GREEN
    };
    let up = if cdi.flag == Some(ToFrom::From) {
        -8.0
    } else {
        8.0
    };
    let tip = [
        pt(x, centre.y - up),
        pt(x + 8.0, centre.y + up),
        pt(x - 8.0, centre.y + up),
    ];
    ui.canvas.edged_polygon(&tip, colour, 1.0, Theme::BLACK);
}
