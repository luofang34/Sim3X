//! Choosing a departure, an arrival or an approach.

use sim_glass::{ButtonLook, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::navdata::{ApproachGuidance, ProcedureKind, ProcedureLeg, final_course};
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit, StoredCommand};

use super::super::View;
use super::super::act::{Act, Entry, ListId, PointFor, Popup, Tabs};
use super::super::forms::{self, Tile};
use super::super::leg_name::{leg_name, leg_part};
use super::super::planning::Worked;
use super::super::style::bold;
use super::radios::{frequency, offer};

const KINDS: [(ProcedureKind, &str); 3] = [
    (ProcedureKind::Approach, "Approach"),
    (ProcedureKind::Arrival, "Arrival"),
    (ProcedureKind::Departure, "Departure"),
];

/// Why no procedure is loaded or flown from the display's own pages.
pub(super) const AT_THE_NAVIGATOR: &str = "Procedures are loaded at the GPS Navigator";

/// The best guidance an approach has, as it is written.
pub(crate) const fn guidance(guidance: ApproachGuidance) -> &'static str {
    match guidance {
        ApproachGuidance::Lpv => "LPV",
        ApproachGuidance::Lp => "LP",
        ApproachGuidance::LpPlusV => "LP+V",
        ApproachGuidance::LnavVnav => "LNAV/VNAV",
        ApproachGuidance::LnavPlusV => "LNAV+V",
        ApproachGuidance::Lnav => "LNAV",
        ApproachGuidance::Ils => "ILS",
        ApproachGuidance::Localizer => "LOC",
        ApproachGuidance::Vor => "VOR",
        ApproachGuidance::Ndb => "NDB",
        ApproachGuidance::Visual => "VISUAL",
    }
}

/// The procedures of a kind at an airport.
pub(super) fn list(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    window: Rect,
    airport: &str,
    kind: ProcedureKind,
) {
    let worked = view.state.worked_on();
    let final_only = worked.takes_final_only(view.suite);
    let title = if final_only {
        "Select Approach"
    } else {
        "Procedures"
    };
    let inside = ui.window(window, title, Some(Act::Nothing));
    let (top, inside) = inside.split_top(50.0);
    let detail = view.cache.detail(airport);
    let named = detail.map_or("", |detail| detail.airport.point.name.as_str());
    let look = ButtonLook::default()
        .sized(PageCaps::ROW)
        .coloured(Theme::CYAN);
    let button = Rect::new(top.x, top.y, top.w, 44.0);
    let other = Act::Enter(Entry::Point(PointFor::Procedures(kind)));
    ui.button(button, &format!("{airport}  {named}"), look, other);
    let mut body = inside;
    if !final_only {
        let (bar, rest) = inside.split_top(50.0);
        kinds(ui, bar, airport, kind);
        body = rest;
    }
    let loaded = worked.plan(view.suite);
    let loaded = loaded.and_then(|plan| plan.procedure(kind));
    let foot = loaded_tiles(view, kind, loaded.is_some());
    let body = super::footer(ui, body, foot);
    let heads: Vec<_> = detail
        .map(|detail| {
            detail
                .procedures
                .iter()
                .filter(|p| p.kind == kind)
                .collect()
        })
        .unwrap_or_default();
    if heads.is_empty() {
        forms::nothing(ui, body, "No procedures available");
        return;
    }
    let place = (ListId::Popup, body, 48.0);
    forms::list(ui, view.state, place, heads.len(), |ui, index, cell| {
        let Some(head) = heads.get(index) else { return };
        let cell = cell.inset(2.0);
        let lit = loaded.is_some_and(|l| head.is_called(&l.key) && l.airport == airport);
        ui.button_body(cell, ButtonLook::default().selected(lit));
        let y = cell.centre().y;
        ui.canvas.text_fitted(
            pt(cell.x + 12.0, y),
            bold(PageCaps::ROW, Theme::WHITE).left(),
            cell.w - 130.0,
            &head.title,
        );
        // The final course alone is flown without any guidance down.
        if kind == ProcedureKind::Approach && !final_only {
            ui.canvas.text(
                pt(cell.right() - 12.0, y),
                bold(PageCaps::LABEL, Theme::GREEN).right(),
                guidance(head.guidance),
            );
        }
        let popup = Popup::Procedure {
            airport: airport.to_owned(),
            key: head.key.clone(),
        };
        ui.hit(cell, Act::Open(popup));
    });
}

/// The three kinds of procedures of `airport`, with the `kind` that is listed selected.
fn kinds(ui: &mut Ui<'_, '_, Act>, bar: Rect, airport: &str, kind: ProcedureKind) {
    let tiles = KINDS
        .map(|(each, name)| {
            let popup = Popup::Procedures {
                airport: airport.to_owned(),
                kind: each,
            };
            Tile::new(name, Act::Instead(popup)).selected(each == kind)
        })
        .to_vec();
    forms::grid(ui, bar, 3, 42.0, tiles);
}

/// What can be done with the procedure of a kind that is in the plan being worked on.
fn loaded_tiles(view: &View<'_>, kind: ProcedureKind, has: bool) -> Vec<Tile> {
    let worked = view.state.worked_on();
    let remove = Act::Edit(PlanEdit::RemoveProcedure(kind));
    let remove = Tile::new("Remove\nLoaded", remove);
    let mut foot = vec![remove.enabled(has && worked.is_open(view.suite))];
    let flown = worked.flown(view.suite).is_some();
    if kind == ProcedureKind::Approach && flown && worked.takes_approaches(view.suite) {
        let plan = |command| Act::All(vec![Act::Send(worked.command(command)), Act::CloseAll]);
        let acts = [
            ("Activate\nApproach", PlanCommand::ActivateApproach),
            ("Activate\nVectors", PlanCommand::VectorsToFinal),
            ("Activate\nMissed", PlanCommand::MissedApproach),
        ];
        let there = if worked.takes_final_only(view.suite) {
            2
        } else {
            acts.len()
        };
        let tiles = acts.map(|(name, command)| Tile::new(name, plan(command)).enabled(has));
        foot.extend(tiles.into_iter().take(there));
    }
    foot
}

/// The buttons that load a procedure into the plan being worked on.
fn loading(
    worked: Worked,
    [airport, key]: [&str; 2],
    transition: Option<String>,
    approach: bool,
) -> Vec<Tile> {
    let load = |activate| {
        let (airport, key, transition) = (airport.to_owned(), key.to_owned(), transition.clone());
        let command = worked.command(match worked {
            Worked::Active | Worked::Navigator => PlanCommand::Load {
                airport,
                key,
                transition,
                activate,
            },
            Worked::Stored(index) => PlanCommand::Stored(StoredCommand::Load {
                index,
                airport,
                key,
                transition,
            }),
        });
        Act::All(vec![Act::Send(command), Act::CloseAll])
    };
    match (worked, approach) {
        (Worked::Stored(_), true) => vec![Tile::new("Select\nApproach", load(false))],
        (Worked::Active | Worked::Navigator, true) => vec![
            Tile::new("Load\nApproach", load(false)),
            Tile::new("Activate\nApproach", load(true)),
        ],
        (_, false) => vec![Tile::new("Load", load(false))],
    }
}

/// One procedure: its transitions, its fixes and loading it.
pub(super) fn one(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    window: Rect,
    airport: &str,
    key: &str,
) {
    let detail = view.cache.detail(airport);
    let head = detail.and_then(|detail| detail.procedures.iter().find(|p| p.key == key));
    let Some(head) = head else {
        let inside = ui.window(window, "Procedure", Some(Act::Nothing));
        forms::nothing(ui, inside, "Not in the database");
        return;
    };
    let title = format!("{airport}  {}", head.title);
    let inside = ui.window(window, &title, Some(Act::Nothing));
    let approach = head.kind == ProcedureKind::Approach;
    // The first choice of an approach is vectors to its final course.
    let mut names = head.transitions.clone();
    if approach || names.is_empty() {
        names.insert(0, if approach { "VECTORS" } else { "NONE" }.to_owned());
    }
    let chosen = view.state.tab(Tabs::Procedures).min(names.len() - 1);
    let transition = names
        .get(chosen)
        .filter(|name| !matches!(name.as_str(), "VECTORS" | "NONE"))
        .cloned();
    let worked = view.state.worked_on();
    let takes = worked.takes_approaches(view.suite);
    let foot = loading(worked, [airport, key], transition.clone(), approach);
    let foot = foot.into_iter().map(|tile| tile.enabled(takes)).collect();
    let mut body = super::footer(ui, inside, foot);
    if !takes {
        let (rest, note) = body.split_bottom(24.0);
        ui.lines(note, AT_THE_NAVIGATOR, bold(PageCaps::LABEL, Theme::YELLOW));
        body = rest;
    }
    let mut legs = view.db.procedure(airport, key, transition.as_deref());
    let last = final_course(&legs).to_vec();
    if worked.takes_final_only(view.suite) {
        legs.clone_from(&last);
    } else {
        body = way_in(ui, body, &names, chosen);
    }
    let aid = detail.and_then(|detail| head.aid(&detail.airport, &last));
    if let Some((name, khz)) = aid.filter(|_| !view.suite.aircraft.navigators.external) {
        let (row, rest) = body.split_top(56.0);
        let tuned = offer(view.suite, &format!("{airport} {name}"), khz);
        frequency(ui, row.inset(2.0), &name, khz, tuned);
        body = rest;
    }
    path(ui, view, body, &legs);
}

/// The transition that is `chosen` of these `names`, and choosing another. Returns the room
/// that is left below.
fn way_in(ui: &mut Ui<'_, '_, Act>, area: Rect, names: &[String], chosen: usize) -> Rect {
    let (top, rest) = area.split_top(64.0);
    let options = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let act = Act::All(vec![Act::Close, Act::Tab(Tabs::Procedures, index)]);
            (name.clone(), act)
        })
        .collect();
    let shown = names.get(chosen).cloned().unwrap_or_default();
    let pick = Tile::new("Transition", super::options::chooser("Transition", options)).value(shown);
    forms::grid(
        ui,
        Rect::new(top.x, top.y, top.w, 54.0),
        1,
        54.0,
        vec![pick],
    );
    rest
}

/// The legs of a procedure, in order.
fn path(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, legs: &[ProcedureLeg]) {
    let place = (ListId::Popup, area, 32.0);
    forms::list(ui, view.state, place, legs.len(), |ui, index, cell| {
        let Some(ProcedureLeg { leg, .. }) = legs.get(index) else {
            return;
        };
        let next = legs.get(index.wrapping_add(1)).map(|next| &next.leg);
        let y = cell.centre().y;
        ui.canvas.runs(
            pt(cell.x + 12.0, y),
            sim_glass::Align::Left,
            &[
                (
                    bold(PageCaps::ROW, Theme::WHITE),
                    &leg_name(view.suite, leg),
                ),
                (bold(PageCaps::LABEL, Theme::LABEL), "  "),
                (bold(PageCaps::LABEL, Theme::LABEL), &leg_part(leg, next)),
            ],
        );
        if let Some(limit) = leg.altitude {
            let text = super::plan::limit(limit);
            let right = pt(cell.right() - 12.0, y);
            ui.canvas
                .text(right, bold(PageCaps::LABEL, Theme::WHITE).right(), &text);
        }
    });
}
