//! The button for emergencies while a glide is flown.

use sim_glass::{PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use super::super::act::{Act, Popup};
use super::super::style::bold;

/// The glide stands on yellow with an edge of amber, like nothing else on the bar.
const EDGE: Rgba8 = Rgba8::rgb(236, 170, 32);
const PATH: Rgba8 = Rgba8::rgb(0, 126, 164);
const INK: Rgba8 = Rgba8::rgb(18, 32, 72);
const LIGHT: Rgba8 = Rgba8::rgb(226, 237, 247);
const SHADE: Rgba8 = Rgba8::rgb(120, 160, 200);

/// How far the path goes down for every pixel across, and how far the nose hangs, radians.
const SLOPE: f32 = 0.82;
const NOSE_DOWN: f32 = 0.21;

/// Draws it in `area`: an aircraft on its way down, and what it is called.
pub(super) fn button(ui: &mut Ui<'_, '_, Act>, area: Rect) {
    ui.canvas
        .rounded(area, 3.0, Some(Theme::YELLOW), Some((2.0, EDGE)));
    let middle = pt(area.centre().x, area.y + 21.0);
    for [from, to] in [[-19.0, -16.4], [-11.6, -8.0], [5.6, 8.6], [13.6, 16.6]] {
        let ends = [from, to].map(|x: f32| pt(middle.x + x, middle.y + x * SLOPE));
        ui.canvas.line(ends[0], ends[1], 4.0, INK);
        ui.canvas.line(ends[0], ends[1], 2.6, PATH);
    }
    ui.canvas.placed(middle, NOSE_DOWN, |canvas| {
        canvas.edged_polygon(&BODY, LIGHT, 1.2, INK);
        canvas.polygon(&BELLY, SHADE);
        canvas.polygon(&CANOPY, INK);
        canvas.edged_polygon(&WING, SHADE, 0.8, INK);
        canvas.line(pt(16.5, -6.0), pt(16.5, 6.0), 1.6, INK);
    });
    let at = pt(area.centre().x, area.bottom() - 9.0);
    ui.canvas
        .text(at, bold(PageCaps::SMALL, Theme::BLACK), "Glide");
    ui.hit(area, Act::Open(Popup::Emergency));
}

/// The aircraft from its right side, the nose at the right, round the middle of its body.
const BODY: [Point; 11] = [
    pt(18.0, 0.0),
    pt(14.5, -2.6),
    pt(8.0, -3.4),
    pt(3.0, -6.2),
    pt(-4.0, -5.6),
    pt(-11.0, -2.6),
    pt(-15.5, -9.0),
    pt(-18.5, -9.0),
    pt(-17.5, -0.6),
    pt(-3.0, 3.6),
    pt(14.0, 2.8),
];
const BELLY: [Point; 4] = [pt(-16.5, -0.2), pt(16.5, 0.6), pt(13.8, 2.2), pt(-3.0, 3.0)];
const CANOPY: [Point; 4] = [pt(7.0, -3.4), pt(2.8, -5.6), pt(-0.6, -5.4), pt(0.4, -3.0)];
const WING: [Point; 4] = [pt(4.0, 0.0), pt(-1.0, 0.0), pt(-6.0, 2.6), pt(4.6, 2.8)];
