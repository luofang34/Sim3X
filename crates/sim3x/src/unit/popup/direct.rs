//! Direct to a waypoint.

use sim_glass::{ButtonLook, GlassError, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::navdata::{NavPoint, PointKind, ProcedureKind};
use sim3x_avionics::suite::fms::{LegKind, PlanCommand};

use super::super::View;
use super::super::act::{Act, Entry, HoldAct, NumberFor, PlaceFor, PointFor, Popup};
use super::super::fields::{self, to_magnetic};
use super::super::forms::{self, Row, Tile};
use super::super::page;
use super::super::painter::Painter;
use super::super::planning::Worked;
use super::super::state::HoldTarget;
use super::super::style::{bold, compass, distance, signed};
use super::super::symbols::{self, Ground};
use super::menus::procedures_airport;

/// Height of the button with the waypoint.
const HEAD_H: f32 = 70.0;
/// Height of what is known of it.
const FACTS_H: f32 = 118.0;
/// Height of the buttons for 2 rows and 3 rows.
const BUTTONS_H: f32 = 152.0;
const BUTTONS_3_H: f32 = 180.0;

/// Draws the window over the whole of `area`: the waypoint, a map with the way to it, and
/// what to do.
pub(super) fn draw(p: &mut Painter<'_>, view: &View<'_>, area: Rect) -> Result<(), GlassError> {
    let point = view.state.offered(view.suite);
    let extra_row =
        view.state.worked_on() == Worked::Active && view.suite.aircraft.navigators.external;
    let buttons_h = if extra_row { BUTTONS_3_H } else { BUTTONS_H };
    let mut map = area;
    p.scene(|ui| {
        let ground = |inside: Rect| {
            let (_, rest) = inside.split_top(HEAD_H + 4.0);
            rest.split_bottom(buttons_h + FACTS_H + 4.0).0
        };
        let [inside, opening] = ui.window_round(area, "Direct-To", Some(Act::Nothing), ground);
        map = opening;
        let (head, rest) = inside.split_top(HEAD_H);
        waypoint(ui, view, head, point);
        let (above, buttons_at) = rest.split_bottom(buttons_h);
        facts(ui, view, above.split_bottom(FACTS_H).1, point);
        buttons(ui, view, buttons_at, point);
    })?;
    page::beside(p, view, map)?;
    p.scene(|ui| ui.canvas.frame(map, 1.5, Theme::EDGE))
}

/// The button with the waypoint, which is pressed to enter another.
fn waypoint(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, head: Rect, point: Option<&NavPoint>) {
    ui.button_body(head, ButtonLook::default());
    ui.hit(head, Act::Enter(Entry::Point(PointFor::Direct)));
    let left = head.x + 56.0;
    let ident = bold(PageCaps::TITLE, Theme::CYAN).left();
    let Some(point) = point else {
        ui.canvas.text(pt(left, head.centre().y), ident, "_____");
        return;
    };
    let place = (pt(head.x + 28.0, head.centre().y), 13.0);
    symbols::known(ui.canvas, view.db, place, point, Ground::Coloured);
    ui.canvas.text(pt(left, head.y + 23.0), ident, &point.ident);
    let name = format!("{}  {}", point.name, point.region);
    ui.canvas.text_fitted(
        pt(left, head.y + 50.0),
        bold(PageCaps::LABEL, Theme::WHITE).left(),
        head.w - 70.0,
        &name,
    );
}

/// Where it is and what is known of it.
fn facts(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, point: Option<&NavPoint>) {
    let suite = view.suite;
    let here = suite.sensed.gps.map(|fix| fix.at);
    let nothing = || "___".to_owned();
    let to = here.zip(point);
    let bearing = to.map_or_else(nothing, |(at, p)| {
        compass(to_magnetic(suite, at.course_deg(p.at)))
    });
    let reach = to.map_or_else(nothing, |(at, p)| distance(at.distance_nm(p.at)));
    let height = point.and_then(|p| p.elevation_ft);
    let elevation = height.map_or_else(nothing, |ft| signed(format!("{ft:.0}")));
    let tuned = point.and_then(|p| p.khz);
    let (frequency, unit) = tuned.map_or_else(Default::default, fields::frequency);
    let cells = [
        ("Bearing", bearing, "°M"),
        ("Distance", reach, "NM"),
        ("Elevation", elevation, "FT"),
        ("Frequency", frequency, unit),
    ];
    for (index, (name, value, unit)) in cells.into_iter().enumerate() {
        let cell = area.cell([2, 2], [index % 2, index / 2], 6.0);
        ui.canvas.frame(cell, 1.0, Theme::RULE);
        let top = pt(cell.centre().x, cell.y + 14.0);
        ui.canvas
            .text(top, bold(PageCaps::LABEL, Theme::LABEL), name);
        let at = pt(cell.centre().x, cell.y + 36.0);
        let style = bold(PageCaps::TITLE, Theme::WHITE);
        forms::measured_within(ui, at, style, cell.w - 12.0, (&value, unit));
    }
}

fn buttons(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, point: Option<&NavPoint>) {
    let worked = view.state.worked_on();
    let open = worked.is_open(view.suite);
    let plan = |command| Act::All(vec![Act::Send(worked.command(command)), Act::CloseAll]);
    let flown = view.state.flown(view.suite);
    let leg = flown.leg.as_ref();
    let direct =
        leg.is_some_and(|leg| matches!(leg.kind, LegKind::DirectTo | LegKind::DirectToPlan(_)));
    let there = leg
        .zip(point)
        .is_some_and(|(leg, point)| *leg.to.ident() == *point.ident);
    let with = |act: fn(Box<NavPoint>) -> Act| {
        point.map_or(Act::Nothing, |point| act(Box::new(point.clone())))
    };
    let go = point.map_or(Act::Nothing, |point| {
        plan(PlanCommand::DirectTo(Box::new(point.clone()), None))
    });
    let hold = point.map_or(Act::Nothing, |point| {
        Act::Hold(HoldAct::Open(HoldTarget::Direct(Box::new(point.clone()))))
    });
    let mut tiles = vec![
        Tile::new("Activate", go)
            .selected(open && point.is_some())
            .enabled(open && point.is_some()),
        Tile::new("Hold", hold).enabled(open && flown.flies_procedures && point.is_some()),
        Tile::new("Resume\nFlight Plan", plan(PlanCommand::CancelDirect))
            .enabled(open && direct && !flown.plan.legs.is_empty()),
        Tile::new("Stop\nNavigation", plan(PlanCommand::Clear)).enabled(open && leg.is_some()),
        Tile::new(
            "Set Course",
            Act::Enter(Entry::Number(NumberFor::DirectCourse)),
        )
        .enabled(open && direct && there),
        Tile::new(
            "Waypoint\nInfo",
            with(|point| Act::Take(PointFor::Look, point)),
        )
        .enabled(point.is_some()),
    ];
    if worked == Worked::Active {
        tiles.extend(page::plan_source(view));
    }
    let rows = tiles.len().div_ceil(3).max(2) as f32;
    let tall = (area.h - forms::GAP * (rows - 1.0)) / rows;
    forms::grid(ui, area, 3, tall, tiles);
}

/// The window's menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let place = Act::Enter(Entry::Place(PlaceFor::Direct));
    let mut rows = vec![Row::Button(
        "Enter Coordinates".to_owned(),
        Act::All(vec![Act::Close, place]),
    )];
    let airport = view
        .state
        .offered(view.suite)
        .filter(|point| point.kind == PointKind::Airport)
        .map(|point| point.ident.to_string())
        .or_else(|| procedures_airport(view));
    let takes = view.state.worked_on().takes_approaches(view.suite);
    if let Some(airport) = airport.filter(|_| takes) {
        let approaches = Popup::Procedures {
            airport,
            kind: ProcedureKind::Approach,
        };
        rows.push(Row::Button(
            "Select Approach".to_owned(),
            Act::Instead(approaches),
        ));
    }
    rows
}
