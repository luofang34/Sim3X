//! The stations beside the graph: where each is, and a button with its name and its load.

use sim_glass::{ButtonLook, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use super::super::super::super::View;
use super::super::super::super::act::{Act, ListId};
use super::super::super::super::forms;
use super::super::super::super::style::bold;
use super::{ASIDE, Carried, DOWN, FOOT, LINE, Scale};

/// From one station to the next, height of its frame, and of the button in it, pixels.
const PITCH: f32 = 98.0;
const FRAME: f32 = 90.0;
const BUTTON: [f32; 2] = [219.0, 80.0];
/// How far the button is from the right end and beneath the top of its frame.
const FROM: [f32; 2] = [5.0, 5.0];

/// The empty aircraft, then every station.
pub(super) fn stations(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    panel: Rect,
    fuel_gal: Option<f64>,
) {
    let suite = view.suite;
    let layout = &suite.aircraft.mass;
    let scale = Scale::new(suite);
    let area = panel.part(
        [ASIDE, DOWN],
        [panel.w - ASIDE - 5.0, panel.h - DOWN - FOOT],
    );
    let place = (ListId::Popup, area, PITCH);
    let count = layout.stations.len() + 1;
    let placed = |arm_in: f64, lb: Option<f64>| {
        let mut told = vec![format!("Arm {arm_in:+.1}")];
        if suite.load.by_moment {
            told.push(format!("Moment {}", scale.moment(lb.map(|lb| lb * arm_in))));
        }
        told
    };
    forms::list(ui, view.state, place, count, |ui, line, cell| {
        let cell = Rect::new(area.x, cell.y + 3.0, panel.w - 2.0 * ASIDE, FRAME);
        ui.canvas.frame(cell, 1.0, Theme::RULE);
        let ([wide, tall], [aside, down]) = (BUTTON, FROM);
        let button = Rect::new(cell.right() - aside - wide, cell.y + down, wide, tall);
        let Some(index) = line.checked_sub(1) else {
            let empty = suite.load.empty_aircraft(layout);
            let lines = placed(empty.arm_in, Some(empty.weight_lb));
            told(ui, cell, Theme::WHITE, &lines);
            let weight = scale.weight(Some(empty.weight_lb));
            let style = bold(PageCaps::ROW, Theme::WHITE);
            for (side, words) in [(-0.5, "Aircraft Empty"), (0.5, weight.as_str())] {
                let at = pt(button.centre().x, cell.centre().y + side * LINE);
                ui.canvas.text(at, style, words);
            }
            return;
        };
        let Some(station) = layout.stations.get(index) else {
            return;
        };
        let carried = Carried::at(suite, index, station, fuel_gal);
        let ink = if carried.lb.is_none_or(|lb| station.holds(lb)) {
            Theme::WHITE
        } else {
            Theme::YELLOW
        };
        let mut lines = placed(station.arm_in, carried.lb);
        lines.push(format!("Max {}", carried.most));
        told(ui, cell, ink, &lines);
        ui.button_body(button, ButtonLook::default());
        named(ui, button, (&station.name, ink), &carried.held);
        ui.hit(button, Act::Enter(carried.entry));
    });
}

fn told(ui: &mut Ui<'_, '_, Act>, cell: Rect, ink: Rgba8, lines: &[String]) {
    let first = cell.centre().y - (lines.len() as f32 - 1.0) * LINE / 2.0;
    for (row, line) in lines.iter().enumerate() {
        let at = pt(cell.x + 9.0, first + row as f32 * LINE);
        ui.canvas.text(at, bold(PageCaps::ROW, ink).left(), line);
    }
}

/// A name over a value. Only the name tells of a load that is too much.
fn named(ui: &mut Ui<'_, '_, Act>, area: Rect, (name, ink): (&str, Rgba8), value: &str) {
    let middle = area.centre();
    let style = bold(PageCaps::ROW, ink);
    ui.canvas
        .text_fitted(pt(middle.x, middle.y - 23.0), style, area.w - 10.0, name);
    let at = pt(middle.x, middle.y + 10.5);
    ui.canvas.text(at, style.coloured(Theme::CYAN), value);
}
