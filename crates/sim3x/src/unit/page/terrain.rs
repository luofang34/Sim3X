//! Terrain and obstacles near the aircraft's altitude, from above and along its track.

mod obstacle;
mod profile;
pub(crate) mod scale;

use sim_glass::{
    Canvas, GlassError, Keep, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt,
};

use sim3x_avionics::suite::Suite;
use sim3x_avionics::suite::settings::{CautionElevation, LookAhead};

use super::super::View;
use super::super::act::{Act, HazardWindow, MapAct, Popup};
use super::super::forms::Row;
use super::super::painter::Painter;
use super::super::style::bold;
use super::alerting::{ALERTS, choice, switch};
use super::chart_frame::{self, Framing};
use super::features;
use super::layers;
use super::warning::level_colour;

pub(crate) use obstacle::{draw as obstacles, plate as obstacle_plate};
pub(super) use profile::draw as profile;

/// The part of `area` for the map, and the one beneath it for the profile while it is wanted.
/// Without a height there is nothing to draw in it, and the map has the whole of `area`, as in
/// the guide's picture of the page crossed out. That it is so too while the terrain aboard
/// cannot be read is our own reading.
pub(super) fn with_profile(suite: &Suite, area: Rect, wanted: bool) -> (Rect, Option<Rect>) {
    if !wanted || layers::Bands::of(suite).is_none() {
        return (area, None);
    }
    let (map, side) = area.split_top(area.h * 0.503);
    (map, Some(side))
}

/// The page.
pub(super) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    area: Rect,
) -> Result<Option<MapProjection>, GlassError> {
    let suite = view.suite;
    let (rect, side) = with_profile(suite, area, suite.settings.hazards.terrain.profile);
    let framing = Framing {
        ahead: true,
        ..Framing::of_scale(rect, view.state.map.scale_nm())
    };
    let Some(map) = chart_frame::frame(suite, &view.state.map, framing) else {
        p.scene(|ui| layers::no_position(ui.canvas, area))?;
        return Ok(None);
    };
    p.scene(|ui| {
        ui.canvas.fill(rect, Theme::BLACK);
        ui.hit(rect, Act::Map(MapAct::Look));
    })?;
    p.shade(rect, &layers::relief(suite, &map, &view.cache.relief))?;
    let room = &mut layers::Room::on(view, &map);
    p.keeping(Keep::Long, |p| layers::points(p, view, &map, room))?;
    p.scene(|ui| ui.clip(rect, |ui| layers::plan(ui.canvas, view, &map, room)))?;
    obstacle::draw(p, view, &map, room)?;
    p.scene(|ui| {
        ui.clip(rect, |ui| {
            impact(ui, view, &map);
            layers::ownship(ui.canvas, suite, &map);
            scale::draw(ui, view, rect, features::left_h(view, rect.w));
            if !suite.settings.hazards.terrain.alerts {
                let at = pt(rect.centre().x, rect.y + 14.0);
                let words = bold(PageCaps::LABEL, Theme::YELLOW);
                ui.canvas.text(at, words, "ALERTS INHIBITED");
            }
            // The height of the aircraft or that of the ground is not known.
            if layers::Bands::of(suite).is_none() {
                layers::crossed_map(ui.canvas, rect);
            }
            // The keys lie over the cross.
            chart_frame::chrome(ui, view, &map);
            features::draw(ui, view, &map);
        });
        if let Some(side) = side {
            profile::draw(ui, view, side);
        }
    })?;
    Ok(Some(map))
}

/// The place a terrain alert is about.
fn impact(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, map: &MapProjection) {
    let alert = view.suite.hazards.terrain;
    let Some((alert, at)) = alert.and_then(|alert| Some((alert, alert.at?))) else {
        return;
    };
    let place = map.project(at.lat_deg, at.lon_deg);
    cross(ui.canvas, place, level_colour(alert.level));
}

/// A cross as large as those of page 222: 17 pixels with its edge.
pub(super) fn cross(c: &mut Canvas<'_>, at: Point, colour: Rgba8) {
    let half = 6.4;
    for (width, colour) in [(6.0, Theme::BLACK), (3.0, colour)] {
        for side in [-1.0_f32, 1.0] {
            let from = pt(at.x - side * half, at.y - half);
            let to = pt(at.x + side * half, at.y + half);
            c.line(from, to, width, colour);
        }
    }
}

/// The page's menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    const BELOW: [(&str, CautionElevation); 3] = [
        ("500ft Below", CautionElevation::Below500),
        ("750ft Below", CautionElevation::Below750),
        ("1000ft Below", CautionElevation::Below1000),
    ];
    const AHEAD: [(&str, LookAhead); 3] = [
        ("60 Seconds", LookAhead::Seconds60),
        ("90 Seconds", LookAhead::Seconds90),
        ("120 Seconds", LookAhead::Seconds120),
    ];
    let setup = view.suite.settings.hazards;
    let terrain = setup.terrain;
    vec![
        choice(
            setup,
            "Caution Elevation",
            terrain.caution,
            &BELOW,
            |s, v| {
                s.terrain.caution = v;
            },
        ),
        choice(
            setup,
            "Look Ahead Time",
            terrain.look_ahead,
            &AHEAD,
            |s, v| {
                s.terrain.look_ahead = v;
            },
        ),
        Row::Button(
            "Alert Sensitivity...".to_owned(),
            Act::Open(Popup::Hazard(HazardWindow::Sensitivity)),
        ),
        switch(setup, "Alerts", ALERTS, |s| &mut s.terrain.alerts),
        switch(setup, "Profile View", ["On", "Off"], |s| {
            &mut s.terrain.profile
        }),
    ]
}
