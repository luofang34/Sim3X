//! The readouts round the compass: wind, minimums and crew alerts.

use sim_glass::{Align, FlightCaps, GroupId, LayerId, Rect, Theme, Ui, polar, pt};

use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::settings::WindView;

use super::super::act::{Act, Entry, Popup, Tool};
use super::super::style::{PLATE, compass, flash, flight};
use super::hsi::MARKS;
use super::left_out::LeftOut;
use super::{Layout, Scene, framed, plates};
use sim3x_avionics::command::{AlertCommand, Command};

/// Crew alerts shown at once.
const ALERTS_SHOWN: usize = 7;
/// Height of a crew alert's line.
const ALERT_PX: f32 = 21.0;
/// Room over the first line and under the last.
const PAD_PX: f32 = 3.5;
/// Height of the mark that there are more.
const MORE_PX: f32 = 20.0;

/// How far right of the compass the window of the alerts begins where there is room, its width,
/// and what it leaves free at the edge of the pane.
const ALERTS_PX: f32 = 138.5;
const ALERTS_W: f32 = 134.5;
const ALERTS_FREE: f32 = 7.5;
/// How far the wind and the minimums reach from the middle of the compass, with what is free
/// beside them.
pub(super) const ROUND_COMPASS: f32 = 254.0;

/// Where the window of the alerts begins.
fn alerts_from(at: &Layout) -> f32 {
    let last = at.area.right() - ALERTS_FREE - ALERTS_W;
    (at.compass.x + ALERTS_PX).min(last)
}

/// Where the window of the alerts ends.
pub(super) fn alerts_end(at: &Layout) -> f32 {
    alerts_from(at) + ALERTS_W
}

pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    ui.canvas.layer(LayerId::Annunciation);
    wind(ui, scene);
    minimums(ui, scene);
}

fn wind(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let suite = scene.suite;
    let view = suite.settings.pfd.wind;
    if view == WindView::Off {
        return;
    }
    let centre = scene.at.compass;
    let plate = Rect::new(centre.x - 249.0, centre.y - 131.5, 92.0, 51.0);
    ui.canvas.rounded(plate, framed::CORNER, Some(PLATE), None);
    let heading = suite.sensed.attitude.and_then(|a| a.heading_deg);
    let (Some(wind), Some(heading)) = (suite.flight.wind, heading) else {
        ui.lines(
            plate,
            "NO WIND\nDATA",
            flight(FlightCaps::LABEL, Theme::WHITE),
        );
        return;
    };
    let heading_true = heading + suite.flight.variation_deg;
    let white = flight(FlightCaps::MARK, Theme::WHITE).of(GroupId::Wind);
    let unit = flight(FlightCaps::FINE, Theme::WHITE);
    let right = plate.right() - 6.0;
    let (upper, lower) = (plate.y + 15.5, plate.y + 36.5);
    match view {
        WindView::Components => {
            let head = wind.head_kt(heading_true);
            let cross = wind.from_right_kt(heading_true);
            // Each value stands at the arrow it belongs to: beside the one across, under the
            // one along.
            let across = if cross >= 0.0 { 270.0 } else { 90.0 };
            let along = if head >= 0.0 { 180.0 } else { 0.0 };
            arrow(ui, pt(plate.x + 21.0, plate.y + 16.0), along);
            arrow(ui, pt(plate.x + 25.5, plate.y + 12.0), across);
            for (x, y, kt) in [(42.0, 12.0, cross), (12.0, 39.0, head)] {
                let text = format!("{:.0}", kt.abs());
                let at = pt(plate.x + x, plate.y + y);
                ui.canvas
                    .runs(at, Align::Left, &[(white, &text), (unit, "KT")]);
            }
        }
        _ => {
            let from = wind.from_deg() - suite.flight.variation_deg;
            arrow(
                ui,
                pt(plate.x + 20.0, plate.centre().y),
                (wind.from_deg() + 180.0 - heading_true) as f32,
            );
            let speed = format!("{:.0}", wind.speed_kt());
            let from = format!("{}°", compass(from));
            ui.canvas.runs(
                pt(right, upper),
                Align::Right,
                &[(white, &speed), (unit, "KT")],
            );
            ui.canvas.runs(
                pt(right - 2.5, lower),
                Align::Right,
                &[(white, &from), (unit, "M")],
            );
        }
    }
}

/// An arrow pointing `deg` clockwise from up.
fn arrow(ui: &mut Ui<'_, '_, Act>, at: sim_glass::Point, deg: f32) {
    let angle = deg.to_radians();
    let tip = polar(at, 12.5, angle);
    let tail = polar(at, -12.5, angle);
    ui.canvas.line(
        tail,
        polar(tip, 6.0, angle + std::f32::consts::PI),
        2.0,
        Theme::WHITE,
    );
    let head = [
        tip,
        polar(tip, 11.0, angle + 2.7),
        polar(tip, 7.5, angle + std::f32::consts::PI),
        polar(tip, 11.0, angle - 2.7),
    ];
    ui.canvas.polygon(&head, Theme::WHITE);
}

fn minimums(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let suite = scene.suite;
    // Between round gauges only a set value has its box.
    if scene.round_gauges() && suite.selections.minimums_ft.is_none() {
        return;
    }
    let centre = scene.at.compass;
    let plate = Rect::new(centre.x + 157.0, centre.y - 131.5, 92.0, 51.0);
    framed::plate(ui.canvas, plate);
    ui.hit(plate, Act::Enter(Entry::Minimums));
    let colour = super::altitude::minimums_colour(suite);
    ui.canvas.text(
        pt(plate.centre().x, plate.y + 15.0),
        flight(FlightCaps::LABEL, Theme::WHITE),
        "BARO MIN",
    );
    let value = flight(FlightCaps::MARK, colour);
    let minimums = suite.selections.minimums_ft;
    let minimums = minimums.map(|ft| format!("{ft:.0}"));
    let shown = minimums.as_deref().map_or((value, "____"), |text| {
        (value.of(GroupId::Selections), text)
    });
    let at = pt(plate.right() - 12.0, plate.y + 36.5);
    let runs = [shown, (flight(FlightCaps::FINE, colour), "FT")];
    ui.canvas.runs(at, Align::Right, &runs);
}

/// How many lines of alerts there is room for from `top` down: in the narrow pane what the
/// standby instrument contradicts stands beneath them.
fn lines_above_the_comparison(scene: &Scene<'_>, top: f32) -> usize {
    let beneath = plates::comparator_window(scene.suite, &scene.at).filter(|_| !scene.at.wide);
    let Some(beneath) = beneath else {
        return ALERTS_SHOWN;
    };
    let room = beneath.y - 4.0 - top - 2.0 * PAD_PX - MORE_PX;
    ((room / ALERT_PX).max(1.0) as usize).min(ALERTS_SHOWN)
}

/// The crew alerts, right of the compass, the most serious first. Returns those there is no
/// room for.
pub(super) fn alerts(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) -> LeftOut {
    let alerts = &scene.suite.alerts.crew;
    if alerts.is_empty() {
        return LeftOut::default();
    }
    let centre = scene.at.compass;
    let top = centre.y - 69.0;
    let room = lines_above_the_comparison(scene, top);
    // A mark under the last line says that there are more.
    let more = alerts.len() > room;
    let shown = alerts.len().min(room);
    let foot_px = if more { MORE_PX } else { 0.0 };
    let height = shown as f32 * ALERT_PX + 2.0 * PAD_PX + foot_px;
    let window = Rect::new(alerts_from(&scene.at), top, ALERTS_W, height);
    ui.canvas
        .rounded(window, 5.0, Some(Theme::BLACK), Some((3.0, MARKS)));
    let seen = Act::Send(Command::Alert(AlertCommand::Acknowledge));
    if more {
        let every = Act::Open(Popup::Tool(Tool::CrewAlerts));
        ui.hit(window, Act::All(vec![seen, every]));
        let foot = pt(window.centre().x, window.bottom() - 6.0);
        let down = [
            foot,
            pt(foot.x - 8.5, foot.y - 14.0),
            pt(foot.x + 8.5, foot.y - 14.0),
        ];
        ui.canvas.polygon(&down, Theme::YELLOW);
    } else {
        ui.hit(window, seen);
    }
    for (index, alert) in alerts.iter().take(shown).enumerate() {
        let y = window.y + PAD_PX + (index as f32 + 0.5) * ALERT_PX;
        let (colour, urgent) = match alert.level {
            AlertLevel::Warning => (Theme::RED, true),
            AlertLevel::Caution => (Theme::YELLOW, false),
            AlertLevel::Advisory => (Theme::WHITE, false),
            AlertLevel::Safe => (Theme::GREEN, false),
        };
        if !urgent || alert.acknowledged || flash(scene.now_s * 2.0) {
            let style = flight(FlightCaps::MARK, colour).left();
            ui.canvas.text(pt(window.x + 7.0, y), style, &alert.text);
        }
    }
    LeftOut::of(alerts.iter().skip(shown).map(|alert| alert.level))
}
