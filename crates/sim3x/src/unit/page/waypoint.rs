//! What is known of a waypoint.

mod directory;
mod facts;
mod frame;
mod frequencies;
mod morse;
mod terminal;

use sim_glass::{GlassError, MapProjection, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::navdata::{NavPoint, PointKind, ProcedureKind};

use super::super::View;
use super::super::act::waypoint_tab::{CHARTS, FREQUENCIES, INFO, NOTICES, RUNWAYS, WEATHER};
use super::super::act::{Act, MapAct, PointFor, Popup, Tabs};
use super::super::detail::Shows;
use super::super::fields::to_magnetic;
use super::super::forms::{self, Row};
use super::super::painter::Painter;
use super::super::planning::Worked;
use super::super::popup::{deleting, editing, is_stored};
use super::super::position::{self, written};
use super::super::style::{bold, compass, distance};
use super::super::symbols;
use super::chart_frame::{self, Framing};
use super::{features, map, runways, weather};

pub(crate) use frame::Frame;
pub(crate) use frequencies::list as frequency_list;

/// Between the sides of the panel and what is in it, pixels.
const SIDES: [f32; 2] = [10.0, 9.5];
/// Between the panel's top and foot and the map of the tab in front, pixels.
const MAP: [f32; 2] = [73.0, 50.0];

/// The page.
pub(super) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    area: Rect,
) -> Result<Option<MapProjection>, GlassError> {
    let point = view.state.subject(view.suite);
    if let Some(chart) = terminal::expanded(view, point) {
        return terminal::page(p, view, area, chart).map(|()| None);
    }
    let frame = Frame::of(area, point);
    let Some(point) = point else {
        p.scene(|ui| {
            frame.draw(ui, view, None);
            forms::nothing(ui, frame.panel, "Touch above to enter a waypoint");
        })?;
        return Ok(None);
    };
    let chosen = view.state.tab(Tabs::Waypoint);
    let is_airport = frame::is_airport(Some(point));
    let mut there = frame::tabs(view).filter(|(index, _)| is_airport && *index == chosen);
    let tab = there.next().map_or(INFO, |(index, _)| index);
    match tab {
        INFO => return about(p, view, &frame, point).map(Some),
        RUNWAYS => runways::draw(p, view, &frame, point)?,
        CHARTS => terminal::draw(p, view, &frame, point)?,
        _ => p.scene(|ui| {
            frame.draw(ui, view, None);
            let inside = frame.panel.inset(4.0);
            match tab {
                FREQUENCIES => frequencies::draw(ui, view, inside, point),
                WEATHER => weather::report(ui, view, inside, &point.ident),
                NOTICES => weather::notices(ui, view, inside, &point.ident),
                _ => directory::draw(ui, view, frame.panel, point),
            }
        })?,
    }
    Ok(None)
}

/// The map round the waypoint and where it is.
fn about(
    p: &mut Painter<'_>,
    view: &View<'_>,
    frame: &Frame<'_>,
    point: &NavPoint,
) -> Result<MapProjection, GlassError> {
    let panel = frame.panel;
    let [above, beneath] = MAP;
    let inside = panel.part([SIDES[0], 0.0], [panel.w - SIDES[0] - SIDES[1], panel.h]);
    let rect = inside.part([0.0, above], [inside.w, panel.h - above - beneath]);
    let framing = Framing::of_scale(rect, view.state.map.scale_nm());
    let centre = view.state.map.centre.unwrap_or(point.at);
    let up = chart_frame::up(view.suite, &view.state.map, framing);
    let map = chart_frame::looking_at(centre, up, framing);
    p.map(chart_frame::ground(view, "page", map));
    map::ground_and_symbols(p, view, &map, None)?;
    p.scene(|ui| {
        ui.clip(rect, |ui| {
            let at = map.project(point.at.lat_deg, point.at.lon_deg);
            // The map may leave it out, or draw an airport over a station that stands there.
            let ground = Shows::on(view, &map).ground();
            symbols::known(ui.canvas, view.db, (at, 11.0), point, ground);
            ui.canvas.ring(at, 15.0, 2.0, Theme::WHITE);
            chart_frame::chrome(ui, view, &map);
            features::draw(ui, view, &map);
        });
        frame.draw(ui, view, Some(rect));
        for y in [rect.y - 3.6, rect.bottom() + 3.4] {
            let line = [pt(rect.x, y), pt(rect.right(), y)];
            ui.canvas.path(&line, 1.0, forms::GROUP);
        }
        facts::draw(ui, view, inside, (point, frame::airport(view, point)));
        position(ui, view, panel, point);
    })?;
    Ok(map)
}

/// The way there and where it is, at the foot of `panel`.
fn position(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, panel: Rect, point: &NavPoint) {
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    if let Some(fix) = view.suite.sensed.gps {
        let bearing = compass(to_magnetic(view.suite, fix.at.course_deg(point.at)));
        let nm = distance(fix.at.distance_nm(point.at));
        let y = panel.bottom() - 24.0;
        for (name, figure, unit, x) in [("Brg", bearing, "°M", 15.0), ("Dist", nm, "NM", 115.5)] {
            let left = panel.x + x;
            let label = style.coloured(Theme::LABEL).left();
            ui.canvas.text(pt(left, y), label, name);
            let after = left + ui.canvas.width(style, name) + 8.0;
            forms::measured_from(ui, pt(after, y), style, (&figure, unit));
        }
    }
    let lines = written(point.at, view.suite.settings.position);
    let widths = lines
        .each_ref()
        .map(|line| ui.canvas.width(style.right(), line));
    let half = widths.into_iter().fold(0.0, f32::max) / 2.0;
    let at = pt(panel.right() - 14.0 - half, panel.bottom() - 25.3);
    position::letter(ui.canvas, at, style, 15.5, &lines);
}

/// The page's menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let Some(point) = view.state.subject(view.suite) else {
        return Vec::new();
    };
    let take = |what| Act::Take(what, Box::new(point.clone()));
    let end = view.suite.fms.plan.legs.len();
    let mut rows = vec![Row::Button("Direct-To".to_owned(), take(PointFor::Direct))];
    if Worked::Active.is_open(view.suite) {
        let add = take(PointFor::Insert(end));
        rows.push(Row::Button("Add to Flight Plan".to_owned(), add));
    }
    if point.kind == PointKind::Airport {
        let approaches = Popup::Procedures {
            airport: point.ident.clone(),
            kind: ProcedureKind::Approach,
        };
        rows.push(Row::Button(
            "Select Approach".to_owned(),
            Act::Instead(approaches),
        ));
    }
    if is_stored(view, point) {
        rows.push(Row::Button(
            "Edit Waypoint".to_owned(),
            Act::Instead(editing(point)),
        ));
        rows.push(Row::Button(
            "Delete Waypoint".to_owned(),
            Act::Instead(deleting(point)),
        ));
    } else {
        rows.push(Row::Button(
            "Show on Map".to_owned(),
            Act::All(vec![
                Act::Show(super::super::act::Page::Map),
                Act::Map(MapAct::Go(point.at)),
            ]),
        ));
    }
    rows
}
