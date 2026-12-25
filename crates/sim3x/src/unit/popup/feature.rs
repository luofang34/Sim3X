//! What is known of something on the map.

use sim_glass::{ButtonLook, PageCaps, Rect, Theme, Ui, pt};

use super::super::View;
use super::super::act::{Act, PointFor, Told};
use super::super::fields;
use super::super::forms;
use super::super::style::bold;
use super::super::symbols::{self, Ground};
use super::offer;

/// Size of the window.
pub(super) const SIZE: [f32; 2] = [448.0, 448.0];
/// From one line to the next.
const LINE: f32 = 26.0;
/// Size of the button of a point, and from one to the next.
const BUTTON: [f32; 2] = [200.0, 79.0];
const PITCH: f32 = 120.0;

pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, told: &Told) {
    ui.window(window, told.kind, Some(Act::Nothing));
    let inside = Rect::new(window.x + 6.0, window.y, window.w - 12.0, window.h);
    let head = bold(PageCaps::TITLE, Theme::WHITE).left();
    let mut y = inside.y + 46.0;
    ui.canvas
        .text_fitted(pt(inside.x, y), head, inside.w, &told.name);
    y += 66.0;
    let style = bold(PageCaps::TITLE, Theme::WHITE).left();
    let names = told.facts.iter();
    let names = names.map(|(name, _)| ui.canvas.width(style, name) + 14.0);
    let column = names.fold(inside.w * 0.3, f32::max);
    for (name, value) in &told.facts {
        ui.canvas.text(pt(inside.x, y), style, name);
        let at = pt(inside.x + column, y);
        match value.strip_suffix("nm") {
            Some(figure) => {
                forms::measured_from(ui, at, style, (figure, "NM"));
            }
            None => ui.canvas.text(at, style, value),
        }
        y += LINE;
    }
    let style = bold(PageCaps::ROW, Theme::WHITE);
    for line in forms::wrapped(ui, style, inside.w, &told.text) {
        ui.canvas.text(pt(inside.x, y), style.left(), &line);
        y += 21.0;
    }
    y += 31.0;
    let [wide, tall] = BUTTON;
    for point in &told.points {
        let button = Rect::new(window.x + 4.0, y, wide, tall);
        let act = Act::All(vec![
            Act::CloseAll,
            Act::Take(PointFor::Look, Box::new(point.clone())),
        ]);
        ui.button(button, "", ButtonLook::default(), act);
        let at = pt(button.x + 16.0, button.centre().y);
        symbols::known(ui.canvas, view.db, (at, 11.0), point, Ground::Coloured);
        let name = pt(button.x + 34.0, button.centre().y);
        ui.canvas.text(
            name,
            bold(PageCaps::TITLE, Theme::WHITE).left(),
            &point.ident,
        );
        // A station's own frequency; a beacon's is for no radio here.
        if let Some(khz) = point.khz.filter(|khz| *khz >= 108_000) {
            let tuner = Rect::new(window.right() - 4.0 - wide, y, wide, tall);
            let (text, _) = fields::frequency(khz);
            let look = ButtonLook::default()
                .sized(PageCaps::TITLE)
                .coloured(Theme::CYAN);
            ui.button(tuner, &text, look, offer(view.suite, &point.ident, khz));
        }
        y += PITCH;
    }
}
