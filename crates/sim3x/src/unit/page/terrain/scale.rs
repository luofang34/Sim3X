//! What the colours of the terrain mean.

use sim_glass::{Align, PageCaps, Rect, Theme, Ui, pt};

use super::super::super::View;
use super::super::super::act::Act;
use super::super::super::style::bold;
use super::super::layers::{self, Bands};

/// Height of a colour and of the box's head, pixels.
const STEP: f32 = 15.0;
/// Width of the box and of a colour in it, pixels.
const WIDE: f32 = 71.0;
const SWATCH: f32 = 16.0;
/// Between the colours of heights and that of ground whose height is not known, which is no
/// step of theirs, pixels.
const APART: f32 = 4.0;
/// Beneath the colours of heights, with that of ground that is not known in it, pixels.
const FOOT: f32 = 30.0;

/// How much of a map's foot the scale takes, with a gap above it.
pub(crate) fn height(view: &View<'_>) -> f32 {
    let steps = Bands::steps(view.suite).len() + 1;
    STEP * (steps + 1) as f32 + FOOT + 4.0
}

/// The scale on a map that shows more than terrain: crossed out while nothing is coloured after
/// it. The page of the terrain is crossed out as a whole then.
pub(crate) fn on_map(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, rect: Rect, foot: f32) {
    let plate = draw(ui, view, rect, foot);
    if Bands::of(view.suite).is_none() {
        layers::crossed(ui.canvas, plate.inset(2.0), 4.0);
    }
}

/// The heights above the aircraft from which on terrain has a colour, and the colour of ground
/// that is not known, at the left edge of `rect` above its `foot`. Gives the plate they stand on.
pub(crate) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, rect: Rect, foot: f32) -> Rect {
    let steps = Bands::steps(view.suite);
    let top = rect.bottom() - foot - height(view) + 4.0;
    let known = STEP * (steps.len() + 2) as f32;
    let plate = Rect::new(rect.x, top, WIDE, known + APART + STEP + 1.0);
    let (head, _) = plate.split_top(STEP);
    ui.canvas.fill(plate, Theme::BLACK);
    ui.canvas.frame(plate, 1.0, Theme::WHITE);
    ui.canvas.frame(head, 1.0, Theme::WHITE);
    let words = bold(PageCaps::SMALL, Theme::WHITE);
    ui.canvas.text(head.centre(), words, "Scale");
    let mut swatch = |y: f32, colour| {
        let swatch = Rect::new(plate.right() - SWATCH - 1.0, y, SWATCH + 1.0, STEP + 1.0);
        ui.canvas.fill(swatch, colour);
        ui.canvas.frame(swatch, 1.0, Theme::WHITE);
    };
    let unknown = plate.y + known + APART;
    swatch(unknown, layers::NOT_COVERED);
    let colours = steps.iter().rev().map(|(colour, _)| *colour);
    for (index, colour) in (1_u8..).zip(colours.chain([Theme::BLACK])) {
        swatch(plate.y + f32::from(index) * STEP, colour);
    }
    let right = plate.right() - SWATCH - 3.0;
    let style = bold(PageCaps::UNIT, Theme::WHITE);
    let unit = style.sized(PageCaps::FINE);
    let at = pt(right, unknown + STEP / 2.0);
    ui.canvas.text(at, style.right(), "No Data");
    for (index, (_, above)) in (2_u8..).zip(steps.iter().rev()) {
        // Written at the edge the colour begins at.
        let at = pt(right, plate.y + f32::from(index) * STEP - 1.0);
        // Over each other, as beside larger figures, the two letters could not be read.
        let runs = [(style, format!("{above:+.0}")), (unit, "FT".to_owned())];
        let runs = runs.each_ref().map(|(style, text)| (*style, text.as_str()));
        ui.canvas.runs(at, Align::Right, &runs);
    }
    plate
}
