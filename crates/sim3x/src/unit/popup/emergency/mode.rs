//! The emergency glide: what begins it, how it goes and what ends it.

use sim_glass::{ButtonLook, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::command::Command;
use sim3x_avionics::suite::emergency_glide::{Destination, GlideCommand};

use super::super::super::View;
use super::super::super::act::{Act, MapAct, Page};
use super::super::super::forms;
use super::super::super::style::bold;

/// What the screen calls the function, and what it says of it.
mod words {
    pub(super) const BEGIN: &str = "Emergency Glide";
    pub(super) const CANCEL: &str = "Cancel Glide";
    pub(super) const ACTIVE: &str = "Emergency Glide Active";
    pub(super) const INACTIVE: &str = "No Emergency Mode Active";
    pub(super) const NOWHERE: &str = "No Airport - Find Alternate Landing Area";
    pub(super) const NONE_IN_RANGE: &str = "No Airports In Glide Range";
}

const fn send(command: GlideCommand) -> Act {
    Act::Send(Command::EmergencyGlide(command))
}

/// Draws the function in `area`, and the button that ends it as the one between the others
/// at the foot of the window.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, between: Rect) {
    let Some(active) = &view.suite.emergency_glide.active else {
        let (begin, status) = area.split_top(106.0);
        let begin = forms::group(ui, begin, "Activate Emergency Mode");
        let look = ButtonLook::default().enabled(view.suite.can_begin_glide());
        let button = Rect::centred(begin.centre(), 170.0, 58.0);
        ui.button(button, words::BEGIN, look, send(GlideCommand::Activate));
        let status = Rect::new(status.x, status.y + 8.0, status.w, status.h - 8.0);
        let status = forms::group(ui, status, "Emergency Mode Status");
        inactive(ui, view, status);
        return;
    };
    let cancel = Rect::centred(between.centre(), super::LIST_W, between.h);
    let look = ButtonLook::default();
    ui.button(cancel, words::CANCEL, look, send(GlideCommand::Cancel));
    let inside = forms::group(ui, area, "Emergency Mode Status");
    let (mut band, rest) = inside.split_top(32.0);
    if let Some(failure) = active.failure {
        let (state, error) = band.split_left(band.w * 0.5);
        banner(ui, error, [Theme::RED, Theme::WHITE], failure.text());
        band = state;
    }
    banner(ui, band, [Theme::YELLOW, Theme::BLACK], words::ACTIVE);
    let rest = Rect::new(rest.x, rest.y + 8.0, rest.w, rest.h - 8.0);
    if let Some(to) = &active.to {
        destination(ui, view, rest, to);
    } else {
        let at = pt(rest.centre().x, rest.y + 40.0);
        let style = bold(PageCaps::ROW, Theme::YELLOW);
        ui.canvas.text_fitted(at, style, rest.w, words::NOWHERE);
    }
}

/// `text` on a band of the first of the colours, lettered in the second.
fn banner(ui: &mut Ui<'_, '_, Act>, band: Rect, [ground, letters]: [Rgba8; 2], text: &str) {
    ui.canvas.fill(band, ground);
    let style = bold(PageCaps::ROW, letters);
    ui.canvas
        .text_fitted(band.centre(), style, band.w - 12.0, text);
}

/// How it stands while nothing is asked of it: where a glide would go.
fn inactive(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let (told, rest) = area.split_top(52.0);
    let quiet = bold(PageCaps::ROW, Theme::LABEL);
    ui.canvas.text(told.centre(), quiet, words::INACTIVE);
    let Some(point) = &view.suite.glide.best else {
        let ends = [rest.x + 14.0, rest.right() - 14.0].map(|x| pt(x, rest.y));
        ui.canvas.line(ends[0], ends[1], 1.5, Theme::RULE);
        let at = pt(rest.centre().x, rest.y + 44.0);
        ui.canvas.text(at, quiet, words::NONE_IN_RANGE);
        return;
    };
    let (button, _) = rest.split_top(88.0);
    super::airport(ui, view, button, [43.0, 68.0], point);
    let at = pt(button.x + button.w * 0.34, button.y + 17.0);
    let caption = bold(PageCaps::LABEL, Theme::WHITE);
    ui.canvas.text(at, caption, "Best Glide Airport");
}

/// The airport it goes to, its runway and its wind.
fn destination(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, to: &Destination) {
    let inside = forms::group(ui, area, "Destination Info");
    let (button, told) = inside.split_top(64.0);
    let Destination { airport, runway } = to;
    ui.button_body(button, ButtonLook::default());
    let (named, map) = button.split_left(button.w * 0.72);
    let [upper, lower] = [button.y + 21.0, button.y + 45.0];
    super::symbol(ui, view, pt(named.x, upper), airport, Theme::MAGENTA);
    super::name(ui, named, lower, airport);
    super::divided(ui, button, map.x);
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    ui.lines(map, "Show\nMap", style);
    let there = Act::Map(MapAct::Go(airport.at));
    ui.hit(button, Act::All(vec![Act::Show(Page::Map), there]));
    let ident = runway.ends.as_deref().or(runway.ident.as_deref());
    super::landing(ui, view, told, airport, &super::described(ident, runway));
}
