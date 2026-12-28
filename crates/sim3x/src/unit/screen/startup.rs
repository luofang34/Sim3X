//! The page power comes on with: the databases aboard, to be read before flight. It has the
//! whole screen, or the half of a page beside flight instruments that work already.

use sim_glass::{ButtonLook, GlassError, PageCaps, Rect, Theme, Ui, pt};

use super::super::View;
use super::super::act::Act;
use super::super::painter::{Painter, SCREEN};
use super::super::popup;
use super::super::style::bold;

/// What this display is not.
const SIMULATION: &str = "For simulation only. Not for navigation.";
/// The button that leaves the page.
const BUTTON: [f32; 2] = [260.0, 72.0];
/// In the half: the lines of the display's name and of the aircraft from its top, where the
/// window begins, and what is free beside the window and round the button.
const LINES: [f32; 2] = [19.0, 45.0];
const WINDOW_AT: f32 = 60.0;
const BESIDE: f32 = 4.0;
const ROUND: f32 = 9.0;

/// Draws it over the whole screen. Returns where the regions of what is on top begin.
pub(super) fn whole(p: &mut Painter<'_>, view: &View<'_>) -> Result<usize, GlassError> {
    p.scene(|ui| {
        ui.canvas.fill(SCREEN, Theme::BLACK);
        let middle = SCREEN.centre().x;
        ui.canvas.text(
            pt(middle, 44.0),
            bold(PageCaps::BANNER, Theme::WHITE),
            "SIM3X",
        );
        ui.canvas.text(
            pt(middle, 90.0),
            bold(PageCaps::ROW, Theme::LABEL),
            &aircraft(view),
        );
        ui.canvas.text(
            pt(middle, 120.0),
            bold(PageCaps::ROW, Theme::YELLOW),
            SIMULATION,
        );
        let window = Rect::centred(pt(middle, 401.5), 600.0, 503.0);
        popup::databases(ui, view, window, popup::ABOUT_ALL);
        button(ui, pt(middle, 706.0));
    })?;
    let mut top_from = 0;
    for open in &view.state.popups {
        top_from = p.hits.len();
        p.scene(|ui| popup::draw(ui, view, open))?;
    }
    Ok(top_from)
}

/// Draws it in the half that a page has.
pub(super) fn half(p: &mut Painter<'_>, view: &View<'_>, area: Rect) -> Result<(), GlassError> {
    p.pane(area);
    p.scene(|ui| {
        ui.canvas.fill(area, Theme::BLACK);
        let middle = area.centre().x;
        let [name, tail] = LINES.map(|y| pt(middle, area.y + y));
        ui.canvas
            .text(name, bold(PageCaps::VALUE, Theme::WHITE), "SIM3X");
        ui.canvas
            .text(tail, bold(PageCaps::ROW, Theme::LABEL), &aircraft(view));
        let [_, high] = BUTTON;
        let (rest, _) = area.split_bottom(high + 2.0 * ROUND);
        let (_, window) = rest.split_top(WINDOW_AT);
        let window = Rect::new(
            window.x + BESIDE,
            window.y,
            window.w - 2.0 * BESIDE,
            window.h,
        );
        let said = format!("{}\n\n{SIMULATION}", popup::ABOUT_GROUND);
        popup::databases(ui, view, window, &[(&said, Theme::YELLOW)]);
        button(ui, pt(middle, area.bottom() - ROUND - high / 2.0));
    })
}

fn aircraft(view: &View<'_>) -> String {
    let aircraft = &view.suite.aircraft;
    format!("{}  {}", aircraft.type_name, aircraft.registration)
}

fn button(ui: &mut Ui<'_, '_, Act>, middle: sim_glass::Point) {
    let [wide, high] = BUTTON;
    let look = ButtonLook::default().sized(PageCaps::VALUE);
    let place = Rect::centred(middle, wide, high);
    ui.button(place, "Continue", look, Act::Continue);
}
