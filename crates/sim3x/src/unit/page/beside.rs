//! The map beside what a page or a window tells of a place.

use sim_glass::{GlassError, MapProjection, Rect};

use super::super::View;
use super::super::act::Act;
use super::super::painter::Painter;
use super::chart_frame::{self, Framing};
use super::{layers, map};

/// Draws it in `rect`, with the keys of its own range. Returns where it looks, unless the
/// place of the aircraft is wanted and not known.
pub(crate) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    rect: Rect,
) -> Result<Option<MapProjection>, GlassError> {
    let Some(sight) = view.state.sight_beside(view.suite, view.cache) else {
        p.scene(|ui| layers::no_position(ui.canvas, rect))?;
        return Ok(None);
    };
    let framing = Framing::of_scale(rect, sight.scale_nm);
    let up = chart_frame::up(view.suite, &view.state.map, framing);
    let map = chart_frame::looking_at(sight.centre, up, framing);
    p.map(chart_frame::ground(view, "page", map));
    map::ground_and_symbols(p, view, &map, None)?;
    p.scene(|ui| {
        // It is for a glance: it is neither dragged nor pointed at.
        ui.hit(rect, Act::Nothing);
        ui.clip(rect, |ui| {
            let zooms = [1, -1].map(Act::ZoomBeside);
            chart_frame::chrome_of(ui, view, &map, zooms);
        });
    })?;
    Ok(Some(map))
}
