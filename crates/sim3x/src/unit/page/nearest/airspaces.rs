//! The airspaces the aircraft is in, near or heading for.

use sim_glass::{ButtonLook, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::navdata::Airspace;
use sim3x_avionics::suite::hazards::{MARGIN_FT, Nearness, Standing, standing};

use super::super::super::View;
use super::super::super::act::{Act, ListId, PointWindow, Popup};
use super::super::super::fields::enroute;
use super::super::super::forms;
use super::super::super::style::bold;

/// The floor and the ceiling, from the ground up where that is the floor.
pub(crate) fn limits(space: &Airspace) -> String {
    let floor = if space.floor_ft > 0.0 {
        format!("{:.0}ft", space.floor_ft)
    } else {
        "SFC".to_owned()
    };
    format!("{floor} - {:.0}ft", space.ceiling_ft)
}

/// How an airspace stands to the aircraft now.
pub(crate) fn standing_of(view: &View<'_>, space: &Airspace) -> Option<Standing> {
    let fix = view.suite.sensed.gps?;
    let altitude_ft = fix.altitude_ft.or(view.suite.flight.altitude_ft)?;
    standing(space, &fix, altitude_ft, MARGIN_FT)
}

/// The words for it, and the colour they are in.
pub(crate) fn status(standing: Standing) -> (&'static str, Rgba8) {
    match standing.nearness {
        Nearness::Ahead => ("Ahead", Theme::WHITE),
        Nearness::Near => ("Near", Theme::WHITE),
        Nearness::NearAndAhead => ("Near & Ahead", Theme::YELLOW),
        Nearness::Inside => ("Inside Airspace", Theme::YELLOW),
    }
}

/// The page.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let mut near: Vec<(&Airspace, Standing)> = view
        .cache
        .airspaces
        .iter()
        .filter_map(|space| Some((space, standing_of(view, space)?)))
        .collect();
    near.sort_by(|(_, one), (_, other)| one.sooner(other));
    if near.is_empty() {
        forms::nothing(ui, area, "No Immediate Airspace");
        return;
    }
    let place = (ListId::Page, area, 74.0);
    forms::list(ui, view.state, place, near.len(), |ui, index, cell| {
        if let Some((space, standing)) = near.get(index) {
            row(ui, cell.inset(2.0), space, *standing);
        }
    });
}

fn row(ui: &mut Ui<'_, '_, Act>, cell: Rect, space: &Airspace, standing: Standing) {
    ui.button_body(cell, ButtonLook::default());
    let left = cell.x + 12.0;
    let right = cell.right() - 12.0;
    let small = bold(PageCaps::LABEL, Theme::WHITE);
    let (words, colour) = status(standing);
    let status = bold(PageCaps::ROW, colour).right();
    // The names end where the status begins.
    let room = right - left - ui.canvas.width(status, words) - 8.0;
    let room = room.min(cell.w - 160.0);
    ui.canvas.text_fitted(
        pt(left, cell.y + 16.0),
        bold(PageCaps::ROW, Theme::CYAN).left(),
        room,
        &space.name,
    );
    let agency = space.agency.as_deref().unwrap_or("____");
    ui.canvas
        .text_fitted(pt(left, cell.y + 36.0), small.left(), room, agency);
    let about = format!("{}   {}", space.class.name(), limits(space));
    ui.canvas
        .text(pt(left, cell.y + 55.0), small.left(), &about);
    ui.canvas.text(pt(right, cell.y + 24.0), status, words);
    if let Some(seconds) = standing.entry_s {
        let at = pt(right, cell.y + 46.0);
        ui.canvas.text(
            at,
            bold(PageCaps::ROW, Theme::WHITE).right(),
            &enroute(seconds),
        );
    }
    let window = PointWindow::Airspace(Box::new(space.clone()));
    ui.hit(cell, Act::Open(Popup::Point(window)));
}
