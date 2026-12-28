//! The engine page: every gauge the strip has no room for, and the fuel computer.

mod apart;
mod fuel;
mod temperature;

pub(crate) use temperature::temperatures;

use sim_glass::{ButtonLook, Canvas, GroupId, Lost, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::aircraft::Gauge;
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::engine::EngineCommand;

use super::super::View;
use super::super::act::{Act, Popup, Tabs, Tool};
use super::super::eis::{BAND, PEAK, Run, Scale, deviation, judged, line};
use super::super::forms::{self, Row};
use super::super::style::bold;

/// The page.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let names = ["Main", "Fuel Calculator"];
    ui.canvas.fill(area, Theme::BENEATH);
    let body = forms::tabs(ui, view.state, area.inset(2.0), Tabs::Engine, &names);
    if view.state.tab(Tabs::Engine) == 0 {
        main(ui, view, body);
    } else {
        fuel::draw(ui, view, body);
    }
}

fn main(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let engine = &view.suite.engine;
    let sensors = &view.suite.sensed.engine;
    let limits = &view.suite.aircraft.engine;
    let (upper, lower) = area.split_top(area.h - 124.0);
    let (left, right) = upper.split_left(upper.w * 0.54);
    if limits.probes.any() {
        let inside = forms::group(ui, left.inset(2.0), "Temperature");
        let (graph, foot) = inside.split_bottom(62.0);
        temperatures(ui, view, graph);
        if limits.probes.exhausts() > 0 {
            let on = engine.lean.is_some();
            let act = Act::Send(Command::Engine(EngineCommand::LeanAssist(!on)));
            let button = Rect::centred(foot.centre(), 130.0, 50.0);
            ui.toggle(button, "Lean Assist", on, ButtonLook::default(), act);
        }
    }
    let (tanks, electrical) = right.split_left(right.w * 0.5);
    let inside = forms::group(ui, tanks.inset(2.0), "Fuel");
    fuel::gauges(ui, view, inside);
    let inside = forms::group(ui, electrical.inset(2.0), "Electrical");
    let (a, b) = inside.split_left(inside.w * 0.5);
    let volts = [(sensors.volts, "")];
    column(
        ui.canvas,
        a,
        &limits.volts,
        ("VOLTS", 1),
        &volts,
        view.now_s,
    );
    let amps = Reading {
        signed: true,
        ..Reading::plain(sensors.amps, "")
    };
    named(ui.canvas, b, "AMPS");
    upright(ui.canvas, b, &limits.amps, 0, &[amps], view.now_s);
    let (figures, foot) = lower.split_bottom(38.0);
    others(ui, view, figures.inset(4.0));
    hours(ui, view, foot.inset(3.0));
}

/// What has no gauge of its own.
fn others(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let engine = &view.suite.engine;
    let sensors = &view.suite.sensed.engine;
    let power = engine
        .power
        .map_or_else(|| "___".to_owned(), |part| format!("{:.0}", part * 100.0));
    let trim = |trim: f64| match (trim * 100.0).round() {
        0.0 => "T.O.".to_owned(),
        part if part > 0.0 => format!("UP {part:.0}"),
        part => format!("DN {:.0}", part.abs()),
    };
    let flaps = sensors.flaps_deg.map(|deg| format!("{deg:.0}°"));
    let used = engine.fuel_used();
    let used = used.map_or_else(|| "___".to_owned(), |gal| format!("{gal:.1}"));
    // The power is worked out from the pressure the engine breathes.
    let breathes = view.suite.aircraft.engine.manifold.is_some();
    let cells = [
        (breathes, "Power", Some(power), "%"),
        (true, "Fuel Used", Some(used), "gal"),
        (true, "Flaps", flaps, ""),
        (true, "Pitch Trim", sensors.pitch_trim.map(trim), ""),
    ];
    let cells = cells.iter().filter(|(known, ..)| *known);
    for (index, (_, name, value, unit)) in cells.enumerate() {
        let cell = area.cell([2, 2], [index % 2, index / 2], 4.0).inset(6.0);
        line(ui.canvas, cell, name, value.as_deref().unwrap_or(""), unit);
        if value.is_none() {
            let place = pt(cell.right() - 22.0, cell.centre().y);
            let place = Rect::centred(place, 44.0, 18.0);
            ui.canvas.lost(place, Lost::GAUGE, |_| {});
        }
    }
}

/// The hours of the engine and those of the aircraft, at the foot of the page.
fn hours(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let engine = &view.suite.engine;
    ui.canvas.rounded(area, 5.0, None, Some((1.5, Theme::EDGE)));
    let y = area.centre().y;
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let left = format!("Engine Hours {:.1}", engine.tach_h);
    ui.canvas.text(pt(area.x + 10.0, y), style.left(), &left);
    let right = format!("Total Hours {:.1}", engine.total_h);
    ui.canvas
        .text(pt(area.right() - 10.0, y), style.right(), &right);
}

/// A value on an upright gauge.
struct Reading<'a> {
    value: Option<f64>,
    /// What stands in its pointer.
    letter: &'a str,
    /// A peak that lean assist found, marked on the scale.
    peak: Option<f64>,
    /// How far above its own peak the value is, lettered in its place.
    above: Option<f64>,
    /// It has a plus above zero as it has a minus below.
    signed: bool,
}

impl<'a> Reading<'a> {
    const fn plain(value: Option<f64>, letter: &'a str) -> Self {
        Self {
            value,
            letter,
            peak: None,
            above: None,
            signed: false,
        }
    }
}

/// The name of an upright gauge.
fn named(c: &mut Canvas<'_>, area: Rect, name: &str) {
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    c.text(pt(area.centre().x, area.y + 17.0), style, name);
}

/// An upright gauge under its name, with a pointer for each value.
fn column(
    c: &mut Canvas<'_>,
    area: Rect,
    gauge: &Gauge,
    (name, decimals): (&str, usize),
    values: &[(Option<f64>, &str)],
    now_s: f64,
) {
    named(c, area, name);
    let readings = values.iter();
    let readings: Vec<_> = readings
        .map(|(value, letter)| Reading::plain(*value, letter))
        .collect();
    upright(c, area, gauge, decimals, &readings, now_s);
}

/// The scale of an upright gauge with a pointer for each value, the first from the left. A
/// value out of limits flashes, and one that is not known has a cross over its side of the
/// gauge.
fn upright(
    c: &mut Canvas<'_>,
    area: Rect,
    gauge: &Gauge,
    decimals: usize,
    readings: &[Reading<'_>],
    now_s: f64,
) {
    let x = area.centre().x;
    let both = readings.len() > 1;
    let scale = Scale {
        band: Rect::new(x - BAND / 2.0, area.y + 60.0, BAND, area.h - 72.0),
        run: Run::Upright,
        both,
    };
    scale.draw(c, gauge);
    let count = readings.len() as f32;
    let longest = format!("{:.decimals$}", gauge.high);
    let longest = c.width(bold(PageCaps::LABEL, Theme::WHITE), &longest);
    let apart = (longest + 6.0).max(32.0);
    for (index, reading) in readings.iter().enumerate() {
        let from_middle = (index as f32 - (count - 1.0) / 2.0) * apart;
        let Some(value) = reading.value else {
            // Each of two values has its own side of the scale.
            let wide = if both { 18.0 } else { 30.0 };
            let middle = pt(x + from_middle * 0.6, scale.band.centre().y);
            let part = Rect::centred(middle, wide, scale.band.h);
            c.lost(part, Lost::GAUGE, |c| scale.draw(c, gauge));
            continue;
        };
        let (colour, hidden) = judged(gauge, value, now_s);
        if !hidden {
            let (text, colour) = match reading.above {
                Some(above) => (deviation(above), PEAK),
                None if reading.signed => (deviation(value), colour),
                None => (format!("{value:.decimals$}"), colour),
            };
            let place = pt(x + from_middle, area.y + 39.0);
            let style = bold(PageCaps::LABEL, colour).of(GroupId::Engine);
            c.text(place, style, &text);
        }
        if let Some(peak) = reading.peak {
            scale.hollow(c, (gauge, peak), index > 0, PEAK);
        }
        let body = if hidden { Theme::RED } else { Theme::WHITE };
        scale.point(c, (gauge, value), index > 0, (body, reading.letter));
    }
}

/// The page's menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let (name, popup) = if view.state.tab(Tabs::Engine) == 0 {
        ("Lean Assist", Popup::LeanAssist)
    } else {
        ("Calibrate Fuel Flow", Popup::Tool(Tool::FlowCalibration))
    };
    let leans = view.suite.aircraft.engine.probes.exhausts() > 0;
    if popup == Popup::LeanAssist && !leans {
        return Vec::new();
    }
    vec![Row::Button(name.to_owned(), Act::Instead(popup))]
}
