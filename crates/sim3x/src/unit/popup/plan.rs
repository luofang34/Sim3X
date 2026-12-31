//! What can be done with a point of a flight plan and with the approach in it.

use sim_glass::{PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::navdata::{AltitudeLimit, NavPoint, PointKind, ProcedureKind};
use sim3x_avionics::suite::fms::{FlightPlan, PlanCommand, PlanEdit, PlanLeg, PointOrigin};

use super::super::View;
use super::super::act::{
    Act, Entry, HoldAct, ListId, NumberFor, PlanWindow, PointFor, Popup, TextFor,
};
use super::super::forms::{self, Row, Tile};
use super::super::leg_name::leg_name;
use super::super::page::of_approach;
use super::super::state::HoldTarget;
use super::super::style::bold;

/// An altitude limit as it is written in the plan.
pub(crate) fn limit(limit: AltitudeLimit) -> String {
    match limit {
        AltitudeLimit::At(ft) => format!("{ft:.0}ft"),
        AltitudeLimit::AtOrAbove(ft) => format!("+{ft:.0}ft"),
        AltitudeLimit::AtOrBelow(ft) => format!("-{ft:.0}ft"),
        AltitudeLimit::Between(low, high) => format!("{low:.0}-{high:.0}ft"),
    }
}

/// Draws a window about a flight plan.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, what: PlanWindow) {
    match what {
        PlanWindow::Point(index) => point(ui, view, window, index),
        PlanWindow::Hold => super::hold::draw(ui, view, window),
        PlanWindow::Options(index) => super::stored::options(ui, view, window, index),
        PlanWindow::Stored(index) => super::stored::editor(ui, view, window, index),
        PlanWindow::Approach => approach(ui, view, window),
        PlanWindow::Navigator => super::navigator::draw(ui, view, window),
        PlanWindow::Received(worked) => super::received::draw(ui, view, window, worked),
    }
}

fn point(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, index: usize) {
    let worked = view.state.worked_on();
    let plan = worked.plan(view.suite);
    let Some((plan, planned)) = plan.and_then(|plan| Some((plan, plan.legs.get(index)?))) else {
        let inside = ui.window(window, "Waypoint", Some(Act::Nothing));
        forms::nothing(ui, inside, "Not in the flight plan");
        return;
    };
    let title = leg_name(view.suite, planned.leg());
    let inside = ui.window(window, &title, Some(Act::Nothing));
    let (head, body) = inside.split_top(30.0);
    let name = pt(head.centre().x, head.y + 12.0);
    let long = planned.point().map_or("", |point| &point.name);
    ui.canvas
        .text_fitted(name, bold(PageCaps::LABEL, Theme::WHITE), head.w, long);
    let mut tiles = Vec::new();
    if worked.flown(view.suite).is_some() {
        tiles.extend(flown(view, planned, index));
    }
    tiles.extend(edited(view, plan, index));
    forms::grid(ui, body, 2, 66.0, tiles);
    let words = match &planned.origin {
        PointOrigin::Pilot => return,
        PointOrigin::Airway(route) => format!("Part of {route}"),
        PointOrigin::Procedure(kind) => {
            let title = plan.procedure(*kind).map(|loaded| loaded.title.as_str());
            format!("Part of {}", title.unwrap_or("a procedure"))
        }
    };
    let foot = pt(inside.centre().x, inside.bottom() - 8.0);
    ui.canvas
        .text(foot, bold(PageCaps::SMALL, Theme::LABEL), &words);
}

/// Flying to a point of a plan that is flown.
fn flown(view: &View<'_>, planned: &PlanLeg, index: usize) -> Vec<Tile> {
    let worked = view.state.worked_on();
    let open = worked.is_open(view.suite);
    let ident = leg_name(view.suite, planned.leg());
    let leg = Popup::asking(
        format!("Activate the leg to {ident}?"),
        Act::Send(worked.command(PlanCommand::ActivateLeg(index))),
    );
    let mut tiles = vec![Tile::new("Activate\nLeg", Act::Instead(leg)).enabled(open && index > 0)];
    if let Some(point) = planned.point() {
        let direct = Act::Take(PointFor::Direct, Box::new(point.clone()));
        tiles.push(Tile::new("Direct-To", direct).enabled(open));
    }
    if let Some(nav) = worked.flown(view.suite) {
        let is_proc_hold = planned.is_hold() && !planned.is_crew_hold();
        let has_crew_hold = planned.is_crew_hold()
            || worked
                .plan(view.suite)
                .and_then(|plan| plan.legs.get(index.wrapping_add(1)))
                .is_some_and(PlanLeg::is_crew_hold);
        let label = if has_crew_hold {
            "Edit\nHold"
        } else {
            "Hold at\nWaypoint"
        };
        let can_hold = open
            && nav.flies_procedures
            && !of_approach(planned)
            && !is_proc_hold
            && planned.ends_at().is_some();
        tiles.push(
            Tile::new(label, Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(index))))
                .enabled(can_hold),
        );
        if planned.is_crew_hold()
            && nav.is_holding()
            && nav.active_index() == Some(index)
            && nav.next_index().is_some()
        {
            let exit = Act::All(vec![
                Act::Send(worked.command(PlanCommand::Resume)),
                Act::CloseAll,
            ]);
            tiles.push(Tile::new("Exit\nHold", exit).enabled(open));
        }
    }
    if of_approach(planned) {
        let act = Act::Send(worked.command(PlanCommand::ActivateApproach));
        let act = Act::All(vec![act, Act::CloseAll]);
        let tile = Tile::new("Activate\nApproach", act);
        tiles.push(tile.enabled(worked.takes_approaches(view.suite)));
    }
    tiles
}

/// Changing the plan at one of its points.
fn edited(view: &View<'_>, plan: &FlightPlan, index: usize) -> Vec<Tile> {
    let Some(planned) = plan.legs.get(index) else {
        return Vec::new();
    };
    let worked = view.state.worked_on();
    let open = worked.is_open(view.suite);
    let ident = planned.ident();
    let insert = |place| Act::Enter(Entry::Point(PointFor::Insert(place)));
    let own = planned.origin == PointOrigin::Pilot;
    let altitude = planned.limit().map_or_else(|| "____".to_owned(), limit);
    let airport = planned
        .point()
        .is_some_and(|point| point.kind == PointKind::Airport);
    let approaches = Popup::Procedures {
        airport: ident.to_owned(),
        kind: ProcedureKind::Approach,
    };
    let look = |point: &NavPoint| Act::Take(PointFor::Look, Box::new(point.clone()));
    let look = planned.point().map_or(Act::Nothing, look);
    let up = PlanEdit::Move(index, index.saturating_sub(1));
    let remove = Popup::asking(
        format!(
            "Remove {} from the flight plan?",
            leg_name(view.suite, planned.leg())
        ),
        Act::Edit(PlanEdit::Remove(index)),
    );
    vec![
        Tile::new("Insert\nBefore", insert(index)).enabled(open),
        Tile::new("Insert\nAfter", insert(index.wrapping_add(1))).enabled(open),
        Tile::new(
            "Load\nAirway",
            Act::Enter(Entry::Text(TextFor::Airway(index))),
        )
        .enabled(open && !of_approach(planned)),
        Tile::new(
            "Altitude",
            Act::Enter(Entry::Number(NumberFor::LimitAt(index))),
        )
        .value(altitude)
        .enabled(open),
        Tile::new("Waypoint\nInfo", look).enabled(planned.point().is_some()),
        Tile::new("Select\nApproach", Act::Instead(approaches))
            .enabled(airport && worked.takes_approaches(view.suite)),
        Tile::new("Move\nUp", Act::All(vec![Act::Edit(up), Act::CloseAll]))
            .enabled(open && own && index > 0),
        Tile::new("Remove", Act::Instead(remove)).enabled(open && !plan.is_fixed(index)),
    ]
}

/// The approach that is loaded and not yet flown.
fn approach(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let worked = view.state.worked_on();
    let flown = worked.flown(view.suite);
    let Some(loaded) = flown.and_then(|flown| flown.approach()) else {
        let inside = ui.window(window, "Approach", Some(Act::Nothing));
        forms::nothing(ui, inside, "No Approach");
        return;
    };
    let title = format!("{} {}", loaded.airport, loaded.title);
    let inside = ui.window(window, &title, Some(Act::Nothing));
    if !worked.is_open(view.suite) {
        forms::nothing(ui, inside, super::procedures::AT_THE_NAVIGATOR);
        return;
    }
    let plan = |name: &str, command| {
        let act = Act::All(vec![Act::Send(worked.command(command)), Act::CloseAll]);
        Row::Button(name.to_owned(), act)
    };
    let remove = PlanEdit::RemoveProcedure(ProcedureKind::Approach);
    let rows = [
        plan("Activate Approach", PlanCommand::ActivateApproach),
        plan("Activate Vectors-to-Final", PlanCommand::VectorsToFinal),
        plan("Remove Approach", PlanCommand::Edit(remove)),
    ];
    forms::form(ui, view.state, ListId::Popup, inside, &rows);
}
