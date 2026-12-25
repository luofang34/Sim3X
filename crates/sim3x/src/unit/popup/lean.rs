//! Lean assist beside any page: the exhaust temperatures and which cylinder peaked.

use sim_glass::{PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::aircraft::ExhaustProbes;
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::engine::EngineCommand;

use super::super::View;
use super::super::act::Act;
use super::super::eis::PEAK;
use super::super::forms::Tile;
use super::super::page;
use super::super::style::bold;

/// Draws the window.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let inside = ui.window(window, "Lean Assist", Some(Act::Nothing));
    let engine = &view.suite.engine;
    let on = engine.lean.is_some();
    let act = Act::Send(Command::Engine(EngineCommand::LeanAssist(!on)));
    let body = super::footer(ui, inside, vec![Tile::new("Lean Assist", act).lamp(on)]);
    page::temperatures(ui, view, Rect::new(body.x, body.y, body.w, 320.0));
    let Some(lean) = &engine.lean else {
        let foot = pt(body.centre().x, body.bottom() - 60.0);
        ui.canvas.text(
            foot,
            bold(PageCaps::ROW, Theme::LABEL),
            "Turn on, then lean slowly",
        );
        return;
    };
    let at_turbine = view.suite.aircraft.engine.probes.exhaust() == ExhaustProbes::TurbineInlet;
    let peak = match lean.first() {
        None if at_turbine => "TIT has not peaked".to_owned(),
        Some(_) if at_turbine => "TIT has peaked".to_owned(),
        None => "No cylinder has peaked".to_owned(),
        Some(first) => format!("Cylinder {} peaked first", first + 1),
    };
    let flow = engine
        .flow_at_peak_gph()
        .map_or_else(String::new, |gph| format!("Fuel flow at peak {gph:.1} GPH"));
    for (index, line) in (0_u8..).zip([peak, flow]) {
        let y = body.bottom() - 80.0 + f32::from(index) * 26.0;
        ui.canvas
            .text(pt(body.centre().x, y), bold(PageCaps::ROW, PEAK), &line);
    }
}
