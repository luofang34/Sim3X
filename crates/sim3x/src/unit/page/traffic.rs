//! Traffic round the aircraft.

mod boxes;
mod on_map;
mod scope;
mod symbol;

use sim_glass::{GlassError, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::suite::hazards::TrafficTrack;
use sim3x_avionics::suite::settings::AltitudeMode;

use super::super::View;
use super::super::act::{Act, HazardAct};
use super::super::forms::Row;
use super::super::painter::Painter;
use super::super::style::bold;
use super::alerting::{ALERTS, choice, switch};
use super::chart_frame::zoom_buttons;

pub(crate) use on_map::{draw as on_map, is_drawn, status, status_in_corner};
pub(crate) use scope::Scope;
pub(super) use scope::{dashed_ring, nose};

/// Beyond the rings.
const OUTSIDE: Rgba8 = Rgba8::rgb(26, 26, 28);
/// What the outer ring leaves of the page's width for the names and the keys beside it, and
/// of its height, pixels.
const BESIDE: f32 = 130.0;
const ABOVE: f32 = 117.0;
/// How much higher than the middle of a tall page the aircraft stands, pixels.
const RAISED: f32 = 17.5;
/// Room beneath the rings for the boxes, pixels.
const FOOT: f32 = 72.0;
/// Symbols nearer together than this lie over each other, pixels.
const TOGETHER_PX: f32 = 34.0;

/// The page.
pub(super) fn draw(p: &mut Painter<'_>, view: &View<'_>, area: Rect) -> Result<(), GlassError> {
    let suite = view.suite;
    let look = &view.state.hazards;
    let setup = suite.settings.hazards.traffic;
    let (_, foot) = area.split_bottom(FOOT);
    let radius = (area.w - BESIDE).min(area.h - ABOVE) / 2.0;
    let spare = (area.h - ABOVE) / 2.0 - radius;
    let middle = area.centre();
    let centre = pt(middle.x, middle.y - RAISED.min(spare));
    p.scene(|ui| {
        ui.canvas.fill(area, OUTSIDE);
        ui.hit(area, Act::Hazard(HazardAct::Choose(None)));
        ui.canvas.disc(centre, radius, Theme::BLACK);
    })?;
    let mut heard = suite.hazards.traffic.iter();
    let chosen = look.chosen.as_deref();
    let chosen = chosen.filter(|ident| heard.any(|track| track.traffic.ident == **ident));
    let shown = Scope {
        ringed: true,
        centre,
        radius,
        rings_nm: &look.rings_nm(),
        idents: setup.idents,
        relative: setup.relative_vectors,
        chosen,
    };
    let placed = shown.draw(p, suite, area)?;
    p.scene(|ui| {
        // Of two that lie over each other the later one is pressed, as it is seen.
        for (track, at) in &placed {
            let ident = Some(track.traffic.ident.clone());
            let act = Act::Hazard(HazardAct::Choose(ident));
            ui.hit(Rect::centred(*at, 44.0, 44.0), act);
        }
        let source = boxes::source(ui, suite, area);
        let sign = pt(source.x, source.bottom() + 7.0);
        let beside = pt(sign.x + on_map::SIGN_PX + 4.0, sign.y);
        on_map::service(ui.canvas, [sign, beside], suite);
        states(ui, suite, area, centre);
        let is_picked =
            |(track, _): &&(&TrafficTrack, Point)| Some(track.traffic.ident.as_str()) == chosen;
        let picked = placed.iter().find(is_picked);
        if let Some((track, at)) = picked {
            boxes::details(ui, suite, foot, track, next(&placed, track, *at));
        }
        if setup.relative_vectors {
            boxes::look_ahead(ui, foot, look.rings_nm()[1]);
        }
        if suite.settings.display.zoom_buttons {
            let below = Rect::new(area.x, area.y + 20.0, area.w, area.h - 20.0);
            let zoom = |steps| Act::Hazard(HazardAct::ZoomTraffic(steps));
            zoom_buttons(ui, below, [zoom(1), zoom(-1)]);
        }
    })
}

/// Which way is up, and that no alert is given.
fn states(ui: &mut Ui<'_, '_, Act>, suite: &Suite, area: Rect, centre: Point) {
    if let Some((_, heading)) = scope::nose(suite) {
        let up = if heading { "HDG UP" } else { "TRK UP" };
        let plate = Rect::new(area.right() - 81.0, area.y + 2.0, 77.0, 20.0);
        ui.canvas.fill(plate, Theme::BLACK);
        ui.canvas.frame(plate, 1.0, Theme::EDGE);
        ui.canvas
            .text(plate.centre(), bold(PageCaps::LABEL, Theme::WHITE), up);
    }
    if !suite.settings.hazards.traffic.in_force().alerts {
        let at = pt(centre.x, area.y + 14.0);
        ui.canvas
            .text(at, bold(PageCaps::LABEL, Theme::YELLOW), "ALERTS INHIBITED");
    }
}

/// The next of the aircraft that stand where `chosen` does, `at` on the screen.
fn next(placed: &[(&TrafficTrack, Point)], chosen: &TrafficTrack, at: Point) -> Option<String> {
    let together = placed
        .iter()
        .filter(|(_, other)| (other.x - at.x).hypot(other.y - at.y) < TOGETHER_PX);
    let mut idents: Vec<&str> = together.map(|(t, _)| t.traffic.ident.as_str()).collect();
    idents.sort_unstable();
    let now = chosen.traffic.ident.as_str();
    let after = idents.iter().find(|ident| **ident > now);
    let next = after.or(idents.first()).copied()?;
    (next != now).then(|| next.to_owned())
}

/// The page's menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    const HEIGHTS: [(&str, AltitudeMode); 4] = [
        ("Above", AltitudeMode::Above),
        ("Normal", AltitudeMode::Normal),
        ("Below", AltitudeMode::Below),
        ("Unrestricted", AltitudeMode::Unrestricted),
    ];
    let setup = view.suite.settings.hazards;
    let now = setup.traffic.altitude;
    let mut rows = Vec::new();
    // What the hidden page could not show is as it is at power-up, and stays so.
    if setup.traffic.page {
        rows.push(switch(setup, "Alerts", ALERTS, |s| &mut s.traffic.alerts));
        rows.push(choice(setup, "Alt Mode", now, &HEIGHTS, |s, v| {
            s.traffic.altitude = v;
        }));
    }
    rows.extend([
        switch(setup, "Flight ID", ["On", "Off"], |s| &mut s.traffic.idents),
        switch(setup, "Relative Vectors", ["On", "Off"], |s| {
            &mut s.traffic.relative_vectors
        }),
        shown(view),
    ]);
    rows
}

/// Takes the page out of the pages, and puts it back.
pub(super) fn shown(view: &View<'_>) -> Row {
    let setup = view.suite.settings.hazards;
    switch(setup, "Traffic Page", ["Show", "Hide"], |s| {
        &mut s.traffic.page
    })
}
