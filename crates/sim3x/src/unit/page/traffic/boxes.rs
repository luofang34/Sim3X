//! The boxes round the rings of the traffic page.

use sim_glass::{ButtonLook, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::sensed::ReceiverState;
use sim3x_avionics::suite::hazards::TrafficTrack;
use sim3x_avionics::suite::settings::AltitudeMode;

use super::super::super::act::{Act, HazardAct};
use super::super::super::forms::measured;
use super::super::super::state::look_ahead_s;
use super::super::super::style::{bold, compass};
use super::symbol;

/// Height of a box beneath the rings, pixels.
const TALL: f32 = 64.0;
/// From one line in a box to the next.
const LINE: f32 = 16.5;

fn plate(ui: &mut Ui<'_, '_, Act>, rect: Rect) {
    ui.canvas
        .rounded(rect, 4.0, Some(Theme::BLACK), Some((1.5, Theme::EDGE)));
}

/// What a line is about, up to a little before its middle, and what it says at its right.
fn told(ui: &mut Ui<'_, '_, Act>, line: Rect, name: &str, (value, unit): (&str, &str), of: Rgba8) {
    let y = line.centre().y;
    let style = bold(PageCaps::LABEL, of);
    let colon = pt(line.x + line.w * 0.47, y);
    ui.canvas.text(colon, style.right(), name);
    measured(ui, pt(line.right(), y), style, (value, unit));
}

/// Names the receiver and says how it is and which heights are shown. What it hears cannot
/// be placed while the display does not know where it is itself, and is then not available.
/// Gives the box this stands in.
pub(super) fn source(ui: &mut Ui<'_, '_, Act>, suite: &Suite, area: Rect) -> Rect {
    let source = Rect::new(area.x + 6.0, area.y + 6.0, 130.0, 58.0);
    plate(ui, source);
    let state = suite.sensed.data_link.state;
    let works = state == ReceiverState::Operating && suite.sensed.gps.is_some();
    let ads = match state {
        ReceiverState::Operating if works => "OPER",
        ReceiverState::Standby => "STBY",
        ReceiverState::Operating | ReceiverState::Unavailable => "UNAVL",
        ReceiverState::Failed => "FAIL",
    };
    let heights = match suite.settings.hazards.traffic.in_force().altitude {
        AltitudeMode::Unrestricted => "UNR",
        AltitudeMode::Normal => "NORM",
        AltitudeMode::Above => "ABV",
        AltitudeMode::Below => "BLW",
    };
    let colour = if works { Theme::WHITE } else { Theme::YELLOW };
    let title = pt(source.centre().x, source.y + 11.0);
    ui.canvas
        .text(title, bold(PageCaps::LABEL, Theme::WHITE), "ADS-B RCVR");
    let under = [source.x, source.right()].map(|x| pt(x, source.y + 21.0));
    ui.canvas.path(&under, 1.0, Theme::EDGE);
    let lines = [("ADS:", ads, colour), ("ALT:", heights, Theme::WHITE)];
    for (index, (name, value, colour)) in (0_u8..).zip(lines) {
        let y = source.y + 22.5 + f32::from(index) * LINE;
        let line = Rect::new(source.x + 8.0, y, source.w - 16.0, LINE);
        told(ui, line, name, (value, ""), colour);
    }
    source
}

/// What is known of the aircraft picked out, and the button that turns to the one behind it:
/// a row in the left of `foot`.
pub(super) fn details(
    ui: &mut Ui<'_, '_, Act>,
    suite: &Suite,
    foot: Rect,
    track: &TrafficTrack,
    next: Option<String>,
) {
    let row = Rect::new(foot.x + 6.0, foot.bottom() - TALL - 4.0, 326.0, TALL);
    plate(ui, row);
    ui.hit(row, Act::Nothing);
    let (name, rest) = row.split_left(122.0);
    let (facts, button) = rest.split_left(106.0);
    let ident = &track.traffic.ident;
    ui.canvas.text_fitted(
        name.centre(),
        bold(PageCaps::LABEL, Theme::WHITE),
        name.w - 8.0,
        ident,
    );
    for x in [facts.x, facts.right()] {
        let ends = [pt(x, row.y + 4.0), pt(x, row.bottom() - 4.0)];
        ui.canvas.path(&ends, 1.0, Theme::EDGE);
    }
    let dashes = || "___".to_owned();
    let closing = track.closing_kt().map(|kt| format!("{kt:.0}"));
    let toward = track.traffic.track_deg;
    let toward = toward.map(|deg| compass(wrap_360(deg - suite.flight.variation_deg)));
    let speed = toward
        .as_ref()
        .map(|_| format!("{:.0}", track.traffic.ground_speed_kt));
    let lines = [
        ("CR:", closing, "KT"),
        ("TRK:", toward, "°"),
        ("GS:", speed, "KT"),
    ];
    for (index, (name, value, unit)) in (0_u8..).zip(lines) {
        let y = facts.y + 7.0 + f32::from(index) * LINE;
        let line = Rect::new(facts.x + 8.0, y, facts.w - 16.0, LINE);
        let value = value.unwrap_or_else(dashes);
        told(ui, line, name, (&value, unit), Theme::WHITE);
    }
    let look = ButtonLook::default()
        .sized(PageCaps::ROW)
        .enabled(next.is_some());
    let act = next.map_or(Act::Nothing, |ident| {
        Act::Hazard(HazardAct::Choose(Some(ident)))
    });
    ui.button(button.inset(4.0), "Next", look, act);
}

/// How far ahead the vectors look while the outer ring stands for `range_nm`.
pub(super) fn look_ahead(ui: &mut Ui<'_, '_, Act>, foot: Rect, range_nm: f64) {
    let rect = Rect::new(foot.right() - 136.0, foot.bottom() - 48.0, 130.0, 44.0);
    plate(ui, rect);
    let ahead = look_ahead_s(range_nm);
    let time = if ahead < 100.0 {
        format!("{ahead:.0} sec")
    } else {
        format!("{:.0} min", ahead / 60.0)
    };
    let x = rect.centre().x;
    let title = bold(PageCaps::LABEL, Theme::WHITE);
    let words = "Relative Vectors";
    ui.canvas
        .text_fitted(pt(x, rect.y + 13.0), title, rect.w - 8.0, words);
    let style = bold(PageCaps::LABEL, symbol::RELATIVE);
    ui.canvas.text(pt(x, rect.y + 32.0), style, &time);
}
