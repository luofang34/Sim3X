//! The correction of the fuel flow sensor.

use sim_glass::{ButtonLook, PageCaps, Rect, Theme, Ui, pt};

use super::super::View;
use super::super::act::{Act, Entry, NumberFor};
use super::super::forms;
use super::super::style::{bold, signed};

/// Size of the window, pixels.
pub(super) const SIZE: [f32; 2] = [424.0, 240.0];
/// The lines round what was used and round the flow, from the corner of the window.
const GROUPS: [Rect; 2] = [
    Rect::new(17.0, 49.0, 188.0, 169.0),
    Rect::new(220.0, 49.0, 187.0, 169.0),
];
/// Size of the button in each, and how far down the window it stands.
const BUTTON: [f32; 2] = [136.0, 70.0];
const BUTTON_DOWN: f32 = 128.0;
/// How far down the window what the sensor counted is named and stands, and the flow.
const NAMED_DOWN: f32 = 76.5;
const COUNTED_DOWN: f32 = 100.5;
const FLOW_DOWN: f32 = 91.5;

/// Draws what the sensor counted over what was really used, and the flow over its correction.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    ui.window(window, "Fuel Flow Calibration", Some(Act::Nothing));
    let engine = &view.suite.engine;
    let typed = |what| Act::Enter(Entry::Number(what));
    let style = bold(PageCaps::TITLE, Theme::WHITE);
    let [used, rate] = GROUPS.map(|r| Rect::new(window.x + r.x, window.y + r.y, r.w, r.h));
    let button = |group: Rect| {
        let [w, h] = BUTTON;
        let left = group.centre().x - w / 2.0;
        Rect::new(left, window.y + BUTTON_DOWN, w, h)
    };

    forms::framed(ui, used, "Fuel Used");
    let estimated = engine.fuel_estimated();
    let middle = |group: Rect, down: f32| pt(group.centre().x, window.y + down);
    ui.canvas.text(
        middle(used, NAMED_DOWN),
        style.sized(PageCaps::ROW),
        "Estimated",
    );
    let shown = estimated.map_or_else(|| "___".to_owned(), |gal| format!("{gal:.1}"));
    let at = middle(used, COUNTED_DOWN);
    forms::measured_within(ui, at, style, used.w, (&shown, "gal"));
    let look = ButtonLook::default();
    let actual = engine
        .fuel_used()
        .map_or_else(|| "___".to_owned(), |gal| format!("{gal:.1}"));
    forms::measured_setting(
        ui,
        button(used),
        ("Actual", (&actual, "gal")),
        look.enabled(estimated.is_some_and(|gal| gal > 0.0)),
        typed(NumberFor::ActualFuel),
    );

    forms::framed(ui, rate, "Fuel Flow");
    let flow = engine.flow_gph(&view.suite.sensed.engine);
    let shown = flow.map_or_else(|| "___".to_owned(), |gph| format!("{gph:.1}"));
    let at = middle(rate, FLOW_DOWN);
    forms::measured_within(ui, at, style, rate.w, (&shown, "GPH"));
    let correction = signed(format!("{:+.1}%", (engine.flow_factor - 1.0) * 100.0));
    let act = typed(NumberFor::FlowAdjustment);
    ui.setting(button(rate), "Adjustment", &correction, look, act);
}
