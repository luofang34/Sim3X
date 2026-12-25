//! The pages of the multi-function side.

mod alerting;
mod bar;
mod beside;
mod chart_frame;
mod charts;
mod checklists;
mod engine;
mod features;
mod info;
pub(super) mod layers;
mod map;
mod map_setup;
mod nearest;
mod picking;
mod plan;
mod runways;
mod terrain;
mod traffic;
mod warning;
mod waypoint;
mod weather;

use sim_glass::{GlassError, MapProjection, Rect, Theme};

use super::View;
use super::act::Page;
use super::forms::Row;
use super::painter::Painter;

pub(crate) use alerting::sensitivity;
pub(crate) use beside::draw as beside;
pub(crate) use chart_frame::{
    Framing, INSET_KEYS_W, cross_failed, frame, frame_keys, ground, inset_chrome, inset_keys,
    looking_at, night, scale, scale_nm, zoom_buttons,
};
pub(crate) use checklists::{emergency as emergency_checklists, outlined};
pub(crate) use engine::temperatures;
pub(crate) use features::{pointed, waypoints_at};
#[cfg(test)]
pub(crate) use layers::Bands;
pub(crate) use layers::{Shading, crossed_map, flown};
pub(crate) use map::{MAP_OPTIONS, map_options, small as small_map};
pub(crate) use map_setup::{map_setup, menu as map_setup_menu, turned_to as turned_to_tab};
pub(crate) use nearest::airspaces::{
    limits as airspace_limits, standing_of as airspace_standing, status as airspace_status,
};
pub(crate) use nearest::{called, figures};
pub(crate) use picking::picked;
pub(crate) use plan::{
    Listed, choices as plan_choices, of_approach, plan_drawn_up, plan_list, source as plan_source,
};
pub(crate) use traffic::Scope;
pub(crate) use warning::draw as warn;
pub(crate) use waypoint::frequency_list;
pub(crate) use weather::{
    data_link_menu, legend as weather_legend, legend_size, next_product,
    products as weather_products, stations as ground_stations, turned_to_product,
};

/// Height of the bar that names the pages.
pub(crate) const BAR_H: f32 = 34.0;

/// Draws the page and the bar beneath it. Returns the projection of the map that can be
/// dragged, if the page has one.
pub(crate) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    area: Rect,
) -> Result<Option<MapProjection>, GlassError> {
    let (body, foot) = area.split_bottom(BAR_H);
    let map = match view.state.page {
        Page::Map => match &view.state.draft {
            Some(draft) => plan::on_map::draw(p, view, body, draft)?,
            None => map::draw(p, view, body)?,
        },
        Page::Charts => charts::draw(p, view, body)?,
        Page::Waypoint => waypoint::draw(p, view, body)?,
        Page::Plan => plan::draw(p, view, body)?,
        Page::Weather => weather::draw(p, view, body)?,
        Page::Terrain => terrain::draw(p, view, body)?,
        Page::Nearest(nearest) => {
            nearest::draw(p, view, body, nearest)?;
            None
        }
        Page::Traffic => {
            traffic::draw(p, view, body)?;
            None
        }
        page => {
            p.scene(|ui| {
                ui.canvas.fill(body, Theme::PANEL);
                match page {
                    Page::Info => info::draw(ui, view, body),
                    Page::Engine => engine::draw(ui, view, body),
                    _ => checklists::draw(ui, view, body),
                }
            })?;
            None
        }
    };
    p.pane(foot);
    p.scene(|ui| bar::draw(ui, view, foot))?;
    Ok(map)
}

/// The page's own menu. That of the map is drawn by [`map_options`].
pub(crate) fn menu(view: &View<'_>) -> Vec<Row> {
    match view.state.page {
        Page::Map => Vec::new(),
        Page::Charts => charts::menu(view),
        Page::Waypoint => waypoint::menu(view),
        Page::Plan => plan::menu(view),
        Page::Weather => weather::menu(view),
        Page::Terrain => terrain::menu(view),
        Page::Traffic => traffic::menu(view),
        Page::Info => info::menu(view),
        Page::Engine => engine::menu(view),
        Page::Checklists => checklists::menu(view),
        Page::Nearest(nearest) => nearest::menu(view, nearest),
    }
}
