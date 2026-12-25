//! The course needle and the bearing pointers.

use sim_glass::{Canvas, Point, Rgba8, Theme, Ui, pt};

use sim3x_avionics::suite::nav::{BearingSource, ToFrom};

use super::super::act::Act;
use super::Scene;
use super::hsi::{Card, RADIUS};

/// Pixels from the centre to full scale.
const FULL_PX: f32 = 61.0;
/// The ring that keeps the bearing pointers apart from the deviation bar.
const RING_PX: f32 = 75.5;
/// How far out the bearing pointers reach.
const POINTERS_PX: f32 = 101.0;

/// The course needle, its deviation bar and the flag that says to or from.
pub(super) fn course(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, card: &Card) {
    let cdi = &scene.suite.nav.cdi;
    let Some(deg) = cdi.course() else { return };
    let colour = super::source::colour(scene.suite);
    // The second receiver's needle is a double line.
    let double = matches!(
        scene.suite.nav.source,
        sim3x_avionics::suite::nav::NavSource::Vloc(1)
    );
    ui.canvas.placed(card.centre, card.angle(deg), |c| {
        for dot in [-2.0_f32, -1.0, 1.0, 2.0] {
            c.ring(pt(dot * FULL_PX / 2.0, 0.0), 4.2, 1.5, Theme::WHITE);
        }
        needle(c, &pointer(double), double, colour);
        needle(c, &bar(0.0, [77.0, 113.0], double), double, colour);
        if let Some(right) = cdi.right {
            let x = (right as f32).clamp(-1.05, 1.05) * FULL_PX;
            needle(c, &bar(x, [-70.0, 70.0], double), double, colour);
        }
        if let (Some(flag), Some(_)) = (cdi.flag, cdi.right) {
            let up = if flag == ToFrom::To { -1.0 } else { 1.0 };
            let shape = [
                pt(0.0, up * 43.0),
                pt(11.3, up * 22.0),
                pt(0.0, up * 25.5),
                pt(-11.3, up * 22.0),
            ];
            needle(c, &shape, false, colour);
        }
    });
}

/// A part of the needle: filled, or as a double line round its shape.
fn needle(c: &mut Canvas<'_>, shape: &[Point], double: bool, colour: Rgba8) {
    if double {
        c.outline(shape, 5.4, Theme::BLACK);
        c.outline(shape, 3.6, colour);
    } else {
        c.edged_polygon(shape, colour, 1.2, Theme::BLACK);
    }
}

/// Half the breadth of the needle's shape, whose line lies outside it when it is double.
const fn half(double: bool) -> f32 {
    if double { 3.0 } else { 2.6 }
}

/// The head of the needle on its shaft.
fn pointer(double: bool) -> [Point; 7] {
    let x = half(double);
    let (tip, barb, neck) = if double {
        (-130.5, pt(10.8, -114.5), -117.5)
    } else {
        (2.5 - RADIUS, pt(13.8, -107.3), -111.3)
    };
    [
        pt(0.0, tip),
        barb,
        pt(x, neck),
        pt(x, -77.0),
        pt(-x, -77.0),
        pt(-x, neck),
        pt(-barb.x, barb.y),
    ]
}

/// The needle's line at `x` from one distance to another.
fn bar(x: f32, [from, to]: [f32; 2], double: bool) -> [Point; 4] {
    let half = half(double);
    let (left, right) = (x - half, x + half);
    [pt(left, from), pt(right, from), pt(right, to), pt(left, to)]
}

/// The course a receiver receives while the plan is still followed: the same needle, thin
/// and white, as what is only a preview is.
pub(super) fn preview(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, card: &Card) {
    let Some(cdi) = &scene.suite.nav.ahead else {
        return;
    };
    ui.canvas
        .placed(card.centre, card.angle(cdi.course_deg), |c| {
            let top = 3.0 - RADIUS;
            let mut stroke = |x: f32, from: f32, to: f32| {
                c.line(pt(x, from), pt(x, to), 4.0, Theme::BLACK);
                c.line(pt(x, from), pt(x, to), 1.8, Theme::WHITE);
            };
            stroke(0.0, top + 22.0, -77.0);
            stroke(0.0, 77.0, 113.0);
            if let Some(right) = cdi.right {
                stroke((right as f32).clamp(-1.05, 1.05) * FULL_PX, -70.0, 70.0);
            }
            let head = [pt(-11.0, top + 22.0), pt(0.0, top), pt(11.0, top + 22.0)];
            c.outline(&head, 1.8, Theme::WHITE);
        });
}

/// The two bearing pointers: one line for the first, a double line for the second.
pub(super) fn bearings(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, card: &Card) {
    let nav = &scene.suite.nav;
    let selected = |source: &BearingSource| *source != BearingSource::Off;
    // The ring keeps the pointers apart from the needle, and says that one is selected
    // even while it has nothing to point at.
    if nav.bearing_sources.iter().any(selected) {
        ui.canvas.ring(card.centre, RING_PX, 1.2, Theme::WHITE);
    }
    for (index, (source, bearing)) in nav.bearing_sources.iter().zip(&nav.bearings).enumerate() {
        let (true, Some(deg)) = (*source != BearingSource::Off, bearing.bearing_deg) else {
            continue;
        };
        ui.canvas.placed(card.centre, card.angle(deg), |c| {
            bearing_pointer(c, index == 1);
        });
    }
}

/// The head of a bearing pointer, up, and its tail, both outside the ring.
fn bearing_pointer(c: &mut Canvas<'_>, double: bool) {
    let barbs = |neck: f32| {
        let (x, y) = (9.3, neck + 8.7);
        [pt(-x, y), pt(0.0, neck), pt(x, y)]
    };
    let (ring, end) = (RING_PX + 1.0, POINTERS_PX);
    let lines: Vec<Vec<Point>> = if double {
        let prong = |x: f32| vec![pt(x, -ring), pt(x, -88.0)];
        vec![
            prong(-5.0),
            prong(5.0),
            barbs(-92.5).to_vec(),
            vec![pt(0.0, -92.5), pt(0.0, -end)],
            vec![pt(-5.0, ring), pt(-5.0, 90.5), pt(5.0, 90.5), pt(5.0, ring)],
            vec![pt(0.0, 90.5), pt(0.0, end)],
        ]
    } else {
        vec![
            vec![pt(0.0, -ring), pt(0.0, -end)],
            barbs(-93.0).to_vec(),
            vec![pt(0.0, ring), pt(0.0, end)],
        ]
    };
    // The dark edge of one line must not cross another.
    for (width, colour) in [(4.4, Theme::BLACK), (2.0, Theme::CYAN)] {
        for line in &lines {
            c.path(line, width, colour);
        }
    }
}
