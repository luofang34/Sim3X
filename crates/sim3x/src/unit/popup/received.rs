//! A plan that has come in, and what to do with it.

use sim_glass::{ButtonLook, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::suite::fms::{Answer, PlanCommand};

use super::super::View;
use super::super::act::Act;
use super::super::forms;
use super::super::planning::Worked;
use super::super::style::bold;
use super::super::symbols;

/// Size of the window.
pub(super) const SIZE: [f32; 2] = [450.0, 352.0];
/// The first button, and from one to the next.
const FIRST: Rect = Rect::new(13.0, 248.0, 119.5, 89.5);
const PITCH: f32 = 152.0;
/// The middle of the words, from the top of the window.
const WORDS_Y: f32 = 145.0;
/// From one line of them to the next, and how many there are.
const LINE_PX: f32 = 26.0;
const LINES: usize = 6;

/// Draws it.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, worked: Worked) {
    let inside = ui.window(window, "Flight Plan Received", Some(Act::Nothing));
    let Some(plan) = worked.received(view.suite) else {
        forms::nothing(ui, inside, "No flight plan is waiting");
        return;
    };
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let points = plan.points().map(|p| p.ident.as_str());
    let points: Vec<_> = points.collect();
    let route = forms::wrapped(ui, style, inside.w - 20.0, &points.join(" "));
    let mut lines: Vec<&str> = plan.name.as_deref().into_iter().collect();
    lines.extend(route.iter().map(String::as_str));
    lines.truncate(LINES);
    let first = window.y + WORDS_Y - (lines.len().saturating_sub(1)) as f32 / 2.0 * LINE_PX;
    for (index, line) in lines.into_iter().enumerate() {
        let at = pt(window.centre().x, first + index as f32 * LINE_PX);
        ui.canvas.text_fitted(at, style, inside.w - 20.0, line);
    }
    let answers = [
        ("Ignore", Answer::Ignore),
        ("Store", Answer::Store),
        ("Activate", Answer::Activate),
    ];
    for (index, (name, answer)) in answers.into_iter().enumerate() {
        let left = window.x + FIRST.x + index as f32 * PITCH;
        let button = Rect::new(left, window.y + FIRST.y, FIRST.w, FIRST.h);
        let sent = Act::Send(worked.command(PlanCommand::Answer(answer)));
        let act = Act::All(vec![Act::Close, sent]);
        ui.button(button, "", ButtonLook::default(), act);
        symbols::answer(ui.canvas, button, answer);
        let at = pt(button.centre().x, button.y + 74.0);
        ui.canvas
            .text(at, bold(PageCaps::LABEL, Theme::WHITE), name);
    }
}
