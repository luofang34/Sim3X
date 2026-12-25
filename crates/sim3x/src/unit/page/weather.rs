//! Weather received over the data link.

mod choice;
mod column;
mod legend;
mod pointed;
mod product;
mod reports;
mod signs;
mod sky;
mod status;

use sim_glass::{GlassError, MapProjection, PageCaps, Rect, Theme, pt};

use super::super::View;
use super::super::act::{Act, HazardAct, HazardWindow, MapAct, Popup, Setup};
use super::super::forms::Row;
use super::super::painter::Painter;
use super::super::style::bold;
use super::chart_frame::{self, Framing};
use super::{features, layers};
use product::Product;

pub(crate) use column::{next_product, turned_to_product};
pub(crate) use legend::{draw as legend, size as legend_size};
pub(crate) use pointed::{Pointed, Report, pointed};
pub(crate) use reports::{notices, report};
pub(crate) use sky::{Ages, areas, ground, shown, symbols};
pub(crate) use status::{data_link_menu, products, stations};

/// The page.
pub(super) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    area: Rect,
) -> Result<Option<MapProjection>, GlassError> {
    let (rect, side) = area.split_left(area.w - column::WIDE);
    p.scene(|ui| column::draw(ui, view, side))?;
    let suite = view.suite;
    let framing = Framing::of_scale(rect, view.state.map.scale_nm());
    let Some(map) = chart_frame::frame(suite, &view.state.map, framing) else {
        p.scene(|ui| layers::no_position(ui.canvas, rect))?;
        return Ok(None);
    };
    p.map(chart_frame::bare_ground(view, "page", map));
    p.scene(|ui| ui.hit(rect, Act::Map(MapAct::Look)))?;
    let products = shown(view, &map);
    ground(p, view, &map, &products)?;
    let foot = features::left_h(view, rect.w);
    let ages = Ages::of(view, &map, &products, foot, p.buffers.faces());
    let room = layers::Room::beside(view, &map, super::map::plate_of(p, ages.as_ref()));
    p.scene(|ui| {
        ui.clip(rect, |ui| areas(ui.canvas, view, &map, &products));
    })?;
    layers::points(p, view, &map, &room)?;
    p.scene(|ui| {
        ui.clip(rect, |ui| {
            symbols(ui.canvas, view, &map, &products);
            layers::plan(ui.canvas, view, &map, &room);
            layers::ownship(ui.canvas, suite, &map);
            chart_frame::chrome(ui, view, &map);
            choice::draw(ui, view, rect, sky::chosen(view));
            features::draw(ui, view, &map);
            if suite.sensed.weather.is_none() {
                let at = pt(rect.centre().x, rect.bottom() - 90.0);
                let style = bold(PageCaps::ROW, Theme::YELLOW);
                ui.canvas.text(at, style, "NO WEATHER DATA");
            }
            if let Some(ages) = &ages {
                ages.draw(ui.canvas);
            }
        });
    })?;
    Ok(Some(map))
}

/// The row that lets the radar pictures of the last hour run, or stops them.
fn animate(view: &View<'_>) -> Row {
    let on = view.state.hazards.animated;
    Row::switch("Animate Weather", on, Act::Hazard(HazardAct::Animate))
}

/// Opens the legend at `product`, or at the first there is.
pub(super) fn legend_act(product: Option<Product>) -> Act {
    let product = product.unwrap_or(Product::Radar);
    let window = Popup::Hazard(HazardWindow::Legend);
    Act::All(vec![legend::turned_to(product), Act::Instead(window)])
}

/// The page's menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let legend = legend_act(Some(sky::chosen(view)));
    let open = |name: &str, popup| Row::Button(name.to_owned(), Act::Instead(popup));
    vec![
        Row::Button("Weather Legend".to_owned(), legend),
        animate(view),
        open("Set Up Map...", Popup::Setup(Setup::Map)),
        open("More Info...", Popup::Hazard(HazardWindow::WeatherInfo)),
    ]
}
