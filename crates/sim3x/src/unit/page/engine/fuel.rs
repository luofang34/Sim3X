//! The fuel computer.

use sim_glass::{Align, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::command::Command;
use sim3x_avionics::suite::engine::EngineCommand;

use super::super::super::View;
use super::super::super::act::{Act, Entry, NumberFor};
use super::super::super::forms::{self, Face, Part};
use super::super::super::style::bold;
use super::column;

/// What an amount changes by at each touch, gallons.
const STEP_GAL: f64 = 1.0;
/// Height of the buttons of the amounts, pixels.
const BUTTON_H: f32 = 78.0;
/// Width of the parts that take away and add, of an amount to begin with, and of the one that
/// makes the amount used zero, pixels.
const STEP_W: f32 = 42.0;
const PRESET_W: f32 = 83.0;
const RESET_W: f32 = 58.0;
/// Fuel flow below which the distance flown on a gallon says nothing, gallons per hour.
const LEAST_FLOW_GPH: f64 = 0.5;

/// The tanks and the fuel pressure.
pub(super) fn gauges(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let sensors = &view.suite.sensed.engine;
    let limits = &view.suite.aircraft.engine;
    let tanks = [(sensors.fuel_left_gal, "L"), (sensors.fuel_right_gal, "R")];
    let (a, b) = area.split_left(area.w * 0.56);
    column(
        ui.canvas,
        a,
        &limits.fuel,
        ("QTY GAL", 0),
        &tanks,
        view.now_s,
    );
    let pressure = [(sensors.fuel_psi, "")];
    let gauge = &limits.fuel_pressure;
    column(ui.canvas, b, gauge, ("PSI", 1), &pressure, view.now_s);
}

/// The tab: the gauges, what the fuel is good for, and the amounts the pilot sets.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let (left, rest) = area.split_left(area.w * 0.28);
    let (figures, computer) = rest.split_left(rest.w * 0.32);
    for part in [left, figures, computer] {
        let edge = Some((1.5, Theme::EDGE));
        ui.canvas.rounded(part.inset(2.0), 6.0, None, edge);
    }
    gauges(ui, view, Rect::new(left.x, left.y + 20.0, left.w, 300.0));
    good_for(ui, view, figures.inset(6.0));
    calculator(ui, view, computer.inset(10.0));
}

/// How long and how far the fuel lasts, in still air, and how far a gallon does.
fn good_for(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let suite = view.suite;
    let engine = &suite.engine;
    let sensors = &suite.sensed.engine;
    let known = |value: Option<f64>, decimals: usize| {
        value.map_or_else(|| "___".to_owned(), |v| format!("{v:.decimals$}"))
    };
    let endurance = engine.endurance_h(sensors).map_or_else(
        || "__:__".to_owned(),
        |hours| {
            let minutes = (hours * 60.0).floor() as u32;
            format!("{}:{:02}", minutes / 60, minutes % 60)
        },
    );
    let speed = suite.flight.tas_kt;
    let range = speed.and_then(|kt| engine.still_air_range_nm(sensors, kt));
    let over_ground = suite.sensed.gps.map(|fix| fix.ground_speed_kt);
    let flow = engine.flow_gph(sensors).filter(|gph| *gph > LEAST_FLOW_GPH);
    let economy = over_ground.zip(flow).map(|(kt, gph)| kt / gph);
    let facts = [
        ("Endurance", endurance, ""),
        ("No-Wind Range", known(range, 0), "nm"),
        ("Economy", known(economy, 1), "mpg"),
    ];
    for (index, (name, value, unit)) in (0_u8..).zip(facts) {
        let place = Rect::new(
            area.x + 4.0,
            area.y + 20.0 + f32::from(index) * 100.0,
            area.w - 8.0,
            84.0,
        );
        ui.canvas
            .rounded(place, 6.0, None, Some((1.5, Theme::EDGE)));
        let (upper, lower) = place.split_top(38.0);
        let title = bold(PageCaps::LABEL, Theme::WHITE);
        ui.canvas
            .text_fitted(upper.centre(), title, place.w - 8.0, name);
        let style = bold(PageCaps::VALUE, Theme::WHITE);
        let runs = [
            (style, value.as_str()),
            (style.sized(PageCaps::SMALL), unit),
        ];
        ui.canvas.runs(lower.centre(), Align::Centre, &runs);
    }
}

/// The amounts the pilot sets: what remains, two amounts to begin with, and beneath a line
/// what was used.
fn calculator(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let aircraft = &view.suite.aircraft;
    let engine = &view.suite.engine;
    let send = |command| Act::Send(Command::Engine(command));
    let row = |y: f32| Rect::new(area.x, area.y + y, area.w, BUTTON_H);
    let remaining = engine.fuel_remaining();
    let shown = remaining.map_or_else(|| "___".to_owned(), |gal| format!("{gal:.1}"));
    let nudged = [-STEP_GAL, STEP_GAL].map(|by| {
        let changed = remaining.unwrap_or(0.0) + by;
        send(EngineCommand::FuelRemaining(changed))
    });
    let some = remaining.is_some_and(|gal| gal > 0.0);
    let set = (NumberFor::FuelRemaining, shown.as_str());
    let place = row(12.0);
    forms::joined(
        ui,
        place,
        amount(place.w, "Fuel Remaining", set, nudged, some),
    );

    let [full, tabs] = [aircraft.fuel_capacity_gal, aircraft.fuel_tabs_gal];
    let place = Rect::centred(row(100.0).centre(), 2.0 * PRESET_W, BUTTON_H);
    let [all, some] = [full, tabs].map(|gal| format!("{gal:.0}"));
    forms::joined(ui, place, [preset(full, &all), preset(tabs, &some)]);

    let rule = area.y + 230.0;
    let ends = [pt(area.x + 12.0, rule), pt(area.right() - 12.0, rule)];
    ui.canvas.path(&ends, 1.5, Theme::RULE);

    let used = engine.fuel_used();
    let shown = used.map_or_else(|| "___".to_owned(), |gal| format!("{gal:.1}"));
    let nudged = [-STEP_GAL, STEP_GAL]
        .map(|by| send(EngineCommand::FuelUsed((used.unwrap_or(0.0) + by).max(0.0))));
    let place = row(260.0);
    let set = (NumberFor::FuelUsed, shown.as_str());
    let [less, value, more] = amount(
        place.w - RESET_W,
        "Fuel Used",
        set,
        nudged,
        used.is_some_and(|gal| gal > 0.0),
    );
    let reset = Part {
        wide: RESET_W,
        face: Face::Named("Reset"),
        enabled: true,
        act: send(EngineCommand::ResetUsed),
    };
    forms::joined(ui, place, [less, value, more, reset]);
}

/// The part that fills in an amount to begin with, to be taken with ENTER.
fn preset(gal: f64, shown: &str) -> Part<'_> {
    let pad = Act::Enter(Entry::Number(NumberFor::FuelRemaining));
    Part {
        wide: PRESET_W,
        face: Face::Figure(shown, "gal"),
        enabled: true,
        act: Act::All(vec![pad, Act::Fill(format!("{gal:.1}"))]),
    }
}

/// The parts of a button `wide` for an amount that is typed when it is pressed, between one
/// that takes some away and one that adds some.
fn amount<'a>(
    wide: f32,
    name: &'a str,
    (typed, gallons): (NumberFor, &'a str),
    [less, more]: [Act; 2],
    some: bool,
) -> [Part<'a>; 3] {
    let step = |face, enabled, act| Part {
        wide: STEP_W,
        face: Face::Named(face),
        enabled,
        act,
    };
    let value = Part {
        wide: wide - 2.0 * STEP_W,
        face: Face::Set(name, (gallons, "gal")),
        enabled: true,
        act: Act::Enter(Entry::Number(typed)),
    };
    [step("-", some, less), value, step("+", true, more)]
}
