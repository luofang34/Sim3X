//! What an autopilot of another maker follows: the bug of the selected heading, or the plan
//! while GPS steering is on.

use sim_glass::{Canvas, FlightCaps, LayerId, Point, Rect, Theme, Ui, pt};

use super::super::act::Act;
use super::super::style::{PLATE, flight};
use super::{Scene, slip};

/// Size of the plate that tells of the steering, and what is left between it and the slip
/// indicator.
const PLATE_SIZE: [f32; 2] = [36.0, 42.0];
const GAP: f32 = 5.0;

/// The bug of the selected heading at `at` on the card's edge, pointing up. It is hollow while
/// nothing follows it.
pub(super) fn bug(canvas: &mut Canvas<'_>, at: Point, hollow: bool) {
    let (inner, notch, outer) = (at.y + 4.0, at.y - 0.5, at.y - 7.5);
    let shape = [
        pt(at.x - 12.0, inner),
        pt(at.x - 12.0, outer),
        pt(at.x - 7.0, outer),
        pt(at.x, notch),
        pt(at.x + 7.0, outer),
        pt(at.x + 12.0, outer),
        pt(at.x + 12.0, inner),
    ];
    if hollow {
        canvas.outline(&shape, 3.6, Theme::BLACK);
        canvas.outline(&shape, 1.8, Theme::CYAN);
    } else {
        canvas.edged_polygon(&shape, Theme::CYAN, 1.4, Theme::BLACK);
    }
}

/// Draws that the autopilot is turned along the plan: beside the slip indicator, a crossed-out
/// bug under a word that is yellow while there is nothing to follow.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    if !scene.suite.selections.gps_steering {
        return;
    }
    let slip = slip::plate(scene);
    let [wide, tall] = PLATE_SIZE;
    let plate = Rect::new(slip.x - GAP - wide, slip.bottom() - tall, wide, tall);
    let steered = scene.suite.gps_turn_deg().is_some();
    let ink = if steered { Theme::WHITE } else { Theme::YELLOW };
    ui.canvas.layer(LayerId::Annunciation);
    ui.canvas.rounded(plate, 5.0, Some(PLATE), None);
    let word = pt(plate.centre().x, plate.y + 11.0);
    ui.canvas.text(word, flight(FlightCaps::UNIT, ink), "GPSS");
    let middle = pt(word.x, plate.y + 29.0);
    bug(ui.canvas, pt(middle.x, middle.y + 1.8), false);
    for rise in [-5.5, 5.5] {
        let ends = [-13.0, 13.0].map(|x: f32| pt(middle.x + x, middle.y - rise * x.signum()));
        ui.canvas.line(ends[0], ends[1], 2.2, Theme::WHITE);
    }
}
