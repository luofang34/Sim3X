//! The active flight plan.

use sim_glass::{GlassError, MapProjection, Rect, Theme, Ui};

use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::ProcedureKind;
use sim3x_avionics::suite::fms::{
    LegKind, Navigation, PlanCommand, PlanEdit, PlanSource, StoredCommand,
};

use super::super::View;
use super::super::act::{Act, DraftAct, Entry, HoldAct, ListId, PlanWindow, Popup, Tool};
use super::super::fields::enroute;
use super::super::forms::{Row, Tile};
use super::super::painter::Painter;
use super::super::planning::Worked;
use super::super::popup::procedures_airport;
use super::super::state::HoldTarget;
use super::chart_frame::{self, Framing};
use super::{features, layers, map};

mod lies;
pub(super) mod on_map;
mod rows;

pub(crate) use rows::{Listed, draw as plan_list, drawn_up as plan_drawn_up, of_approach};

/// Where the map is, from the corner of the page, and how much wider the page is, pixels.
const MAP: [f32; 4] = [10.0, 9.0, 13.0, 229.0];
/// Room between the map and the list and beneath the list, pixels.
const APART: f32 = 11.0;

/// The page.
pub(super) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    area: Rect,
) -> Result<Option<MapProjection>, GlassError> {
    let [x, y, beside, tall] = MAP;
    let picture = Rect::new(area.x + x, area.y + y, area.w - beside, tall);
    let map = map_above(p, view, picture)?;
    p.scene(|ui| {
        for part in area.around(picture) {
            ui.canvas.fill(part, Theme::BENEATH);
        }
        ui.panel(picture, None);
        let top = picture.bottom() + APART;
        let foot = area.bottom() - APART + 1.0;
        let panel = Rect::new(picture.x, top, picture.w, foot - top);
        ui.panel(panel, Some(Theme::WINDOW));
        list(ui, view, panel);
    })?;
    Ok(map)
}

fn map_above(
    p: &mut Painter<'_>,
    view: &View<'_>,
    rect: Rect,
) -> Result<Option<MapProjection>, GlassError> {
    let framing = Framing::of_scale(rect, view.state.map.scale_nm());
    let Some(map) = chart_frame::frame(view.suite, &view.state.map, framing) else {
        p.scene(|ui| layers::no_position(ui.canvas, rect))?;
        return Ok(None);
    };
    p.map(chart_frame::ground(view, "page", map));
    map::ground_and_symbols(p, view, &map, None)?;
    p.scene(|ui| {
        ui.clip(rect, |ui| {
            chart_frame::chrome(ui, view, &map);
            features::draw(ui, view, &map);
        });
    })?;
    Ok(Some(map))
}

fn list(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let suite = view.suite;
    let descent = suite.vnav.path.and_then(|path| path.to_descent_s);
    let time = descent.map_or_else(|| "__:__".to_owned(), enroute);
    let vnav = Tile::new("VNAV ETE", Act::Open(Popup::Vnav)).value(time);
    let mut buttons: Vec<Tile> = source(view).into_iter().collect();
    buttons.push(vnav);
    if let Some(listed) = Listed::of(Worked::Active, suite) {
        plan_list(ui, view, (ListId::Page, area), &listed, buttons);
    }
}

/// Which navigator's plan steers, and changing to the other; none where there is only one.
pub(crate) fn source(view: &View<'_>) -> Option<Tile> {
    if !view.suite.aircraft.navigators.external {
        return None;
    }
    let (name, other) = match view.suite.fms.source {
        PlanSource::Navigator => ("External", PlanSource::Internal),
        PlanSource::Internal => ("Internal", PlanSource::Navigator),
    };
    let swap = Act::Send(Command::Plan(PlanCommand::Source(other)));
    Some(Tile::new("FPL Source", swap).value(name))
}

/// The page's menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let mut rows = choices(view, Worked::Active);
    rows.push(Row::Button(
        "Flight Plan List".to_owned(),
        Act::Instead(Popup::Tool(Tool::StoredPlans)),
    ));
    rows
}

/// What a menu offers for the plan being `worked` on. Where it may only be read that is
/// the course held on it.
pub(crate) fn choices(view: &View<'_>, worked: Worked) -> Vec<Row> {
    let Some(flown) = worked.flown(view.suite) else {
        return Vec::new();
    };
    if !worked.is_open(view.suite) {
        return held_course(worked, flown);
    }
    let send =
        |name: &str, command| Row::Button(name.to_owned(), Act::SendClose(worked.command(command)));
    let mut rows = Vec::new();
    if worked.takes_approaches(view.suite) {
        rows.extend(select_approach(view));
        rows.extend(approach_rows(worked, flown));
    }
    if worked == Worked::Active {
        rows.push(Row::Button(
            "Edit on Map".to_owned(),
            Act::Draft(DraftAct::Begin),
        ));
    }
    if !flown.plan.legs.is_empty() {
        if worked == Worked::Active {
            rows.push(send(
                "Save Copy",
                PlanCommand::Stored(StoredCommand::Save(None)),
            ));
            if view.suite.aircraft.navigators.external {
                rows.push(send("Send to Navigator", PlanCommand::Send));
            }
        }
        if flown.approach().is_some() {
            let remove = PlanEdit::RemoveProcedure(ProcedureKind::Approach);
            rows.push(send("Remove Approach", PlanCommand::Edit(remove)));
        } else {
            let act = Act::Edit(PlanEdit::Invert);
            rows.push(Row::sure("Invert", "Invert the active flight plan?", act));
        }
    }
    rows.extend(held_course(worked, flown));
    if flown.flies_procedures && view.suite.sensed.gps.is_some() {
        rows.push(Row::Button(
            "Hold at PPOS".to_owned(),
            Act::All(vec![
                Act::Close,
                Act::Hold(HoldAct::Open(HoldTarget::PresentPosition)),
            ]),
        ));
    }
    let on_hold = flown.is_holding()
        || flown.has_pending_hold()
        || flown.leg.as_ref().is_some_and(|leg| leg.to.is_hold());
    if on_hold {
        let exit = if flown.active_index().is_some() && flown.next_index().is_some() {
            PlanCommand::Resume
        } else if flown
            .leg
            .as_ref()
            .is_some_and(|leg| leg.kind == LegKind::DirectTo)
            && !flown.plan.legs.is_empty()
        {
            PlanCommand::CancelDirect
        } else {
            PlanCommand::Clear
        };
        rows.push(send("Exit Hold", exit));
    }
    if let Some(ahead) = flown.hold_ahead() {
        rows.push(send(
            &format!("Skip Hold {}", ahead.ident()),
            PlanCommand::SkipHold,
        ));
    }
    if flown.leg.is_some() {
        rows.push(send("Resume Flight Plan", PlanCommand::CancelDirect));
        rows.push(send("Stop Navigation", PlanCommand::Clear));
    }
    rows
}

fn select_approach(view: &View<'_>) -> Option<Row> {
    let approaches = Popup::Procedures {
        airport: procedures_airport(view)?,
        kind: ProcedureKind::Approach,
    };
    let open = Act::Instead(approaches);
    Some(Row::Button("Select Approach".to_owned(), open))
}

/// Holding a course through the waypoint flown to, and releasing it. The course on a final
/// approach is not the pilot's to choose. Of the external navigator's plan the display
/// changes a course only while one is held there.
fn held_course(worked: Worked, flown: &Navigation) -> Vec<Row> {
    let held = flown.obs_deg().is_some();
    let external = worked == Worked::Active && flown.source == PlanSource::Navigator;
    let free = flown.guidance.is_some() && !flown.on_vectors() && !external;
    let mut rows = Vec::new();
    if held || free {
        // The keypad takes the menu's place.
        let enter = Act::All(vec![Act::Close, Act::Enter(Entry::Obs(worked))]);
        rows.push(Row::Button("Set OBS and Hold".to_owned(), enter));
    }
    if held {
        let release = Act::SendClose(worked.command(PlanCommand::Obs(None)));
        rows.push(Row::Button("Release Hold".to_owned(), release));
    }
    rows
}

/// What the menu offers for flying the approach in the plan: once it is flown vectors, with
/// a lamp that tells when they are, and before that a window of its own.
fn approach_rows(worked: Worked, flown: &Navigation) -> Vec<Row> {
    let Some(loaded) = flown.approach() else {
        return Vec::new();
    };
    let send = |command| Act::Send(worked.command(command));
    let first = if flown.on_vectors() {
        let cancel = send(PlanCommand::ActivateApproach);
        Row::Lamp("Cancel Vectors-to-Final".to_owned(), true, cancel)
    } else if flown.approach_active() {
        let vectors = send(PlanCommand::VectorsToFinal);
        Row::Lamp("Vectors".to_owned(), false, vectors)
    } else {
        Row::Button(
            format!("{} {}", loaded.airport, loaded.title),
            Act::Instead(Popup::Plan(PlanWindow::Approach)),
        )
    };
    let mut rows = vec![first];
    if !flown.final_course_only {
        let missed = Act::SendClose(worked.command(PlanCommand::MissedApproach));
        rows.push(Row::Button("Activate Missed Approach".to_owned(), missed));
    }
    rows
}
