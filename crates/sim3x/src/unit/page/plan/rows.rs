//! A flight plan as a list: its legs, two columns of figures about every leg, and their
//! sums. The active plan and those in memory look alike.

use sim_glass::{Align, ButtonLook, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::ProcedureKind;
use sim3x_avionics::suite::fms::{FlightPlan, Navigation, PlanLeg, PointOrigin};

use super::super::super::View;
use super::super::super::act::{Act, Entry, ListId, NumberFor, PlanWindow, PointFor, Popup, Tabs};
use super::super::super::fields::{enroute, to_magnetic};
use super::super::super::forms;
use super::super::super::leg_name::{is_heading, leg_name, leg_part};
use super::super::super::planning::Worked;
use super::super::super::popup::{chooser, limit};
use super::super::super::style::{bold, compass, distance};
use super::super::super::symbols::{self, Ground};
use super::lies::{Lies, PAGE, UNIT};

/// Width of a column of figures.
const COLUMN_W: f32 = 96.0;

/// What a column of figures shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Course,
    Leg,
    Total,
    LegTime,
    TotalTime,
    LegFuel,
    TotalFuel,
    Altitude,
}

const COLUMNS: [(Column, &str); 8] = [
    (Column::Course, "Leg\nDTK"),
    (Column::Leg, "Leg\nDist"),
    (Column::Total, "Total\nDist"),
    (Column::LegTime, "Leg\nETE"),
    (Column::TotalTime, "Total\nETE"),
    (Column::LegFuel, "Leg\nFuel"),
    (Column::TotalFuel, "Fuel\nReqd"),
    (Column::Altitude, "Alt"),
];

/// The two columns shown, chosen as one number so a tab remembers both.
fn columns(view: &View<'_>) -> [usize; 2] {
    let packed = view.state.tab(Tabs::Plan);
    [packed % 8, (packed / 8 + 1) % 8]
}

/// Offers another figure for a column.
fn pick_column(chosen: [usize; 2], place: usize) -> Act {
    let options = COLUMNS
        .iter()
        .enumerate()
        .map(|(index, (_, label))| {
            let mut columns = chosen;
            if let Some(column) = columns.get_mut(place) {
                *column = index;
            }
            let [first, second] = columns;
            let packed = first + 8 * ((second + 7) % 8);
            let act = Act::All(vec![Act::Close, Act::Tab(Tabs::Plan, packed)]);
            (label.replace('\n', " "), act)
        })
        .collect();
    chooser("Data Field", options)
}

/// The figures of one leg.
#[derive(Clone, Copy, Default)]
struct Leg {
    /// True, as all courses are until they are lettered.
    course_deg: Option<f64>,
    nm: Option<f64>,
    total_nm: Option<f64>,
}

/// A flight plan and what its figures are worked out with.
pub(crate) struct Listed<'a> {
    plan: &'a FlightPlan,
    /// Place of the active leg.
    active: Option<usize>,
    /// That leg is the final course, flown to from vectors.
    vectors: bool,
    speed_kt: Option<f64>,
    flow_gph: Option<f64>,
    /// The plan's own speed and fuel flow are what counts.
    planned: bool,
    /// The plan may be changed here.
    open: bool,
    lies: &'static Lies,
    legs: Vec<Leg>,
}

impl<'a> Listed<'a> {
    /// The plan being `worked` on: as it is flown, or as it lies in memory.
    pub(crate) fn of(worked: Worked, suite: &'a Suite) -> Option<Self> {
        let mut listed = match worked.flown(suite) {
            Some(flown) => Self::flown(flown, worked.is_open(suite), suite),
            None => worked.plan(suite).map(Self::stored)?,
        };
        if worked == Worked::Navigator {
            listed.lies = &UNIT;
        }
        Some(listed)
    }

    /// A plan that is flown: on the ground worked out with what the pilot planned, in the
    /// air with what is measured.
    fn flown(flown: &'a Navigation, open: bool, suite: &'a Suite) -> Self {
        let plan = &flown.plan;
        let grounded = suite.sensed.on_ground;
        let (speed_kt, flow_gph) = if grounded {
            (plan.speed_kt, plan.fuel_gph)
        } else {
            let speed = suite.sensed.gps.map(|fix| fix.ground_speed_kt);
            let flow = suite.engine.flow_gph(&suite.sensed.engine);
            (speed, flow.or(plan.fuel_gph))
        };
        let guided = flown.guidance.map(|g| (g.shown_deg, g.distance_nm));
        Self {
            plan,
            active: flown.active_index(),
            vectors: flown.on_vectors(),
            speed_kt: speed_kt.filter(|kt| *kt >= 1.0),
            flow_gph: flow_gph.filter(|gph| *gph > 0.0),
            planned: grounded,
            open,
            lies: &PAGE,
            legs: legs(plan, flown.active_index(), guided),
        }
    }

    /// A plan in memory.
    fn stored(plan: &'a FlightPlan) -> Self {
        Self {
            plan,
            active: None,
            vectors: false,
            speed_kt: plan.speed_kt,
            flow_gph: plan.fuel_gph,
            planned: true,
            open: true,
            lies: &PAGE,
            legs: legs(plan, None, None),
        }
    }

    fn figure(
        &self,
        suite: &Suite,
        column: Column,
        leg: Leg,
        planned: Option<&PlanLeg>,
    ) -> (String, &'static str) {
        let hours = |nm: Option<f64>| nm.zip(self.speed_kt).map(|(nm, speed)| nm / speed);
        let time = |nm| {
            let time = hours(nm).map(|hours| enroute(hours * 3_600.0));
            (time.unwrap_or_else(|| "__:__".to_owned()), "")
        };
        let fuel = |nm| {
            let gallons = hours(nm).zip(self.flow_gph).map(|(h, flow)| h * flow);
            let gallons = gallons.map(|gallons| format!("{gallons:.1}"));
            (gallons.unwrap_or_else(|| "__._".to_owned()), "GAL")
        };
        let miles = |nm: Option<f64>| {
            let nm = nm.map_or_else(|| "__._".to_owned(), distance);
            (nm, "NM")
        };
        match column {
            Column::Course => {
                let course = leg.course_deg.map(|deg| compass(to_magnetic(suite, deg)));
                (course.unwrap_or_else(|| "___".to_owned()), "°M")
            }
            Column::Leg => miles(leg.nm),
            Column::Total => miles(leg.total_nm),
            Column::LegTime => time(leg.nm),
            Column::TotalTime => time(leg.total_nm),
            Column::LegFuel => fuel(leg.nm),
            Column::TotalFuel => fuel(leg.total_nm),
            Column::Altitude => {
                let at = planned.and_then(PlanLeg::limit).map(limit);
                (at.unwrap_or_else(|| "____".to_owned()), "")
            }
        }
    }
}

/// The figures of every leg: a flown one has none, the active one counts from the
/// aircraft, and without one all count from the start of the plan.
fn legs(plan: &FlightPlan, active: Option<usize>, guided: Option<(f64, Option<f64>)>) -> Vec<Leg> {
    let mut total = 0.0;
    let figures = plan.figures().into_iter().enumerate();
    figures
        .map(|(index, lies)| {
            if active.is_some_and(|active| index < active) {
                return Leg::default();
            }
            let flown = guided.filter(|_| active == Some(index));
            let nm = flown.map_or(lies.nm, |(_, nm)| nm);
            total += nm.unwrap_or(0.0);
            Leg {
                course_deg: flown.map(|(course, _)| course).or(lies.course_deg),
                nm,
                total_nm: nm.map(|_| total),
            }
        })
        .collect()
}

/// Draws the plan. `buttons` are what stands at the left over the list.
pub(crate) fn draw(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    (id, area): (ListId, Rect),
    listed: &Listed<'_>,
    buttons: Vec<forms::Tile>,
) {
    let lies = listed.lies;
    let [head_h, row_h, foot_h] = lies.parts;
    let (head, rest) = area.split_top(head_h);
    over_list(ui, view, head, listed, buttons);
    let (rows, foot) = rest.split_bottom(foot_h);
    let legs = &listed.plan.legs;
    let within = if lies.framed { 4.0 } else { 0.0 };
    let window = Rect::new(area.x + within, rows.y, area.w - 2.0 * within, rows.h);
    let place = (id, window, row_h);
    let count = legs.len() + usize::from(listed.open);
    forms::list(ui, view.state, place, count, |ui, index, cell| {
        let cell = if lies.framed {
            // The bar of the list has room beside the rows.
            let cell = Rect::new(area.x, cell.y, area.w, cell.h);
            let line = Rect::new(cell.x + 32.0, cell.y + 4.0, cell.w - 42.0, cell.h - 9.0);
            ui.canvas.frame(line, 1.0, forms::ROUND_ROW);
            cell
        } else {
            cell
        };
        if let Some(planned) = legs.get(index) {
            row(ui, view, (cell, index), planned, listed);
            return;
        }
        let [left, top, _, shorter] = lies.point;
        let wide = cell.w - left - lies.beside + 9.0;
        let button = Rect::new(cell.x + left, cell.y + top, wide, cell.h - shorter);
        let act = Act::Enter(Entry::Point(PointFor::Insert(legs.len())));
        ui.button(button, "Add Waypoint", ButtonLook::default(), act);
    });
    totals(ui, foot, view.suite, columns(view), listed);
}

/// How far the list on the page is drawn up to show the active leg, `index`, with the one
/// before it, pixels.
pub(crate) fn drawn_up(suite: &Suite, index: usize) -> f32 {
    const IN_SIGHT: usize = 3;
    let [_, row_h, _] = PAGE.parts;
    let rows = Listed::of(Worked::Active, suite).map_or(0, |listed| {
        listed.plan.legs.len() + usize::from(listed.open)
    });
    let last = rows.saturating_sub(IN_SIGHT);
    index.saturating_sub(1).min(last) as f32 * row_h
}

/// The buttons over the list: those given, what the pilot plans with, and the two that say
/// what the columns show.
fn over_list(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    head: Rect,
    listed: &Listed<'_>,
    buttons: Vec<forms::Tile>,
) {
    let mut left = buttons;
    if listed.planned {
        left.extend(planned(listed.plan).map(|tile| tile.enabled(listed.open)));
    }
    let [x, y, tall, pitch] = listed.lies.buttons;
    let from = head.right() - COLUMN_W * 2.0;
    let room = from - head.x - x;
    let pitch = pitch.min(room / left.len().max(1) as f32);
    for (index, mut tile) in left.into_iter().enumerate() {
        tile.look = tile.look.sized(PageCaps::LABEL);
        let at = head.x + x + index as f32 * pitch;
        tile.draw(ui, Rect::new(at, head.y + y, pitch - 4.0, tall));
    }
    let chosen = columns(view);
    for (place, column) in chosen.into_iter().enumerate() {
        let at = from + COLUMN_W * place as f32;
        let button = Rect::new(at, head.y + y, COLUMN_W - 5.0, tall);
        let label = COLUMNS.get(column).map_or("", |(_, label)| *label);
        let look = ButtonLook::default();
        ui.button(button, label, look, pick_column(chosen, place));
    }
    if listed.lies.framed {
        across(ui, head, head.bottom() - 1.0, Theme::FRAME);
    }
}

/// A line over the whole width at `y`.
fn across(ui: &mut Ui<'_, '_, Act>, area: Rect, y: f32, colour: Rgba8) {
    let ends = [pt(area.x + 6.0, y), pt(area.right() - 5.0, y)];
    ui.canvas.path(&ends, 1.5, colour);
}

/// The speed and the fuel flow the pilot plans with.
fn planned(plan: &FlightPlan) -> [forms::Tile; 2] {
    let fuel = plan.fuel_gph.map(|gph| format!("{gph:.1}"));
    let speed = plan.speed_kt.map(|kt| format!("{kt:.0}"));
    let tile = |name, value: Option<String>, (blank, unit), number| {
        let value = value.unwrap_or_else(|| String::from(blank));
        let tile = forms::Tile::new(name, Act::Enter(Entry::Number(number)));
        tile.value(format!("{value} {unit}"))
    };
    [
        tile("Plan Fuel", fuel, ("__._", "GPH"), NumberFor::PlanFuel),
        tile("Plan Spd", speed, ("___", "KT"), NumberFor::PlanSpeed),
    ]
}

/// The name of a leg's point, or for one of a procedure the name of that.
fn named(plan: &FlightPlan, planned: &PlanLeg) -> String {
    let loaded = match planned.origin {
        PointOrigin::Procedure(kind) => plan.procedure(kind),
        _ => None,
    };
    loaded.map_or_else(
        || {
            planned
                .point()
                .map(|point| point.name.clone())
                .unwrap_or_default()
        },
        |loaded| format!("{} - {}", loaded.airport, loaded.title),
    )
}

/// The arrow at the active leg, with the letters of a final course flown from vectors.
fn marker(ui: &mut Ui<'_, '_, Act>, at: Point, vectors: bool) {
    let tail = if vectors {
        for (letter, down) in [("V", -13.0), ("T", 0.0), ("F", 13.0)] {
            let place = pt(at.x + 5.0, at.y + down);
            ui.canvas
                .text(place, bold(PageCaps::SMALL, Theme::WHITE), letter);
        }
        at.x + 14.0
    } else {
        ui.canvas.line(
            pt(at.x + 4.0, at.y),
            pt(at.x + 14.0, at.y),
            3.0,
            Theme::MAGENTA,
        );
        at.x + 12.0
    };
    let head = [
        pt(at.x + 22.0, at.y),
        pt(tail, at.y - 6.0),
        pt(tail, at.y + 6.0),
    ];
    ui.canvas.polygon(&head, Theme::MAGENTA);
}

fn row(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    (cell, index): (Rect, usize),
    planned: &PlanLeg,
    listed: &Listed<'_>,
) {
    let active = listed.active == Some(index);
    let [left, top, narrower, shorter] = listed.lies.point;
    if active {
        let at = pt(cell.x + left - 31.0, cell.centre().y);
        marker(ui, at, listed.vectors);
    }
    let body = Rect::new(
        cell.x + left,
        cell.y + top,
        cell.w - left - narrower,
        cell.h - shorter,
    );
    let [sign, name_at, called] = listed.lies.lettered;
    let on = |place: Point| pt(body.x + place.x, body.y + place.y);
    ui.button_body(body, ButtonLook::default());
    if active {
        ui.canvas.frame(body, 2.5, Theme::FOCUS);
    }
    let place = (on(sign), 8.0);
    if let Some(point) = planned.point() {
        symbols::known(ui.canvas, view.db, place, point, Ground::Coloured);
    }
    let colour = match (active, is_heading(planned.leg())) {
        (true, _) => Theme::MAGENTA,
        (false, true) => Theme::WHITE,
        (false, false) => Theme::CYAN,
    };
    let name = bold(PageCaps::VALUE, colour);
    let next = listed.plan.legs.get(index.wrapping_add(1));
    let part = leg_part(planned.leg(), next.map(PlanLeg::leg));
    ui.canvas.runs(
        on(name_at),
        Align::Left,
        &[
            (name, &leg_name(view.suite, planned.leg())),
            (name.sized(PageCaps::LABEL), "  "),
            (name.sized(PageCaps::LABEL), &part),
        ],
    );
    ui.canvas.text_fitted(
        on(called),
        bold(PageCaps::ROW, Theme::WHITE).left(),
        body.w - called.x - 8.0,
        &named(listed.plan, planned),
    );
    if let Some(at) = planned.limit() {
        let right = pt(body.right() - 8.0, on(name_at).y);
        let style = bold(PageCaps::LABEL, Theme::CYAN).right();
        ui.canvas.text(right, style, &limit(at));
    }
    ui.hit(body, Act::Open(Popup::Plan(PlanWindow::Point(index))));
    let colour = if active { Theme::MAGENTA } else { Theme::WHITE };
    let leg = listed.legs.get(index).copied().unwrap_or_default();
    for (place, column) in columns(view).into_iter().enumerate() {
        if let Some((column, _)) = COLUMNS.get(column) {
            let shown = listed.figure(view.suite, *column, leg, Some(planned));
            let x = cell.right() - COLUMN_W * (1 - place) as f32 - listed.lies.beside;
            let at = pt(x, cell.centre().y);
            forms::measured(ui, at, bold(PageCaps::TITLE, colour), (&shown.0, shown.1));
        }
    }
}

fn totals(
    ui: &mut Ui<'_, '_, Act>,
    foot: Rect,
    suite: &Suite,
    chosen: [usize; 2],
    listed: &Listed<'_>,
) {
    let framed = listed.lies.framed;
    let colour = if framed { Theme::FRAME } else { Theme::RULE };
    across(ui, foot, foot.y, colour);
    let y = foot.centre().y;
    let style = bold(PageCaps::ROW, Theme::WHITE);
    ui.canvas
        .text(pt(foot.x + foot.w * 0.38, y), style, "Total");
    if listed.legs.is_empty() {
        return;
    }
    let nm = listed.legs.iter().rev().find_map(|leg| leg.total_nm);
    let whole = Leg {
        course_deg: None,
        nm,
        total_nm: nm,
    };
    for (place, column) in chosen.into_iter().enumerate() {
        let column = COLUMNS.get(column).map(|(column, _)| *column);
        let sums = |c: &Column| !matches!(c, Column::Course | Column::Altitude);
        if let Some(column) = column.filter(sums) {
            let shown = listed.figure(suite, column, whole, None);
            let x = foot.right() - COLUMN_W * (1 - place) as f32 - listed.lies.beside;
            forms::measured(
                ui,
                pt(x, y),
                style.sized(PageCaps::TITLE),
                (&shown.0, shown.1),
            );
        }
    }
}

/// Whether `planned` belongs to the approach.
pub(crate) fn of_approach(planned: &PlanLeg) -> bool {
    planned.origin == PointOrigin::Procedure(ProcedureKind::Approach)
}
