//! The window that comes up when terrain or traffic threatens.

use sim_glass::{GlassError, PageCaps, Point, Rect, Theme, Ui, polar, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::{AlertCommand, Command};
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::hazards::{HazardAlert, Threat};

use super::super::View;
use super::super::act::{Act, Page};
use super::super::painter::Painter;
use super::super::style::bold;
use super::chart_frame::{self, Framing};
use super::{layers, terrain, traffic};

/// Size of the window, and how far it stands from the left side and the foot of the page.
const SIZE: [f32; 2] = [155.0, 177.0];
const APART: f32 = 1.0;
/// Room for the title at the top, and how far down its letters stand.
const HEAD: f32 = 24.0;
const TITLE_DOWN: f32 = 14.0;
/// Width of the line round the window, and how round its corners are.
const EDGE: f32 = 2.5;
const CORNER: f32 = 4.5;
/// What a mile takes in the terrain window, pixels.
const TERRAIN_MILE: f32 = 20.0;
/// How far beneath the middle of it the aircraft stands, pixels.
const AHEAD: f32 = 39.0;
/// What a mile may take in the traffic window, pixels: the first at which every alert is in
/// sight with its altitude.
const TRAFFIC_MILE: [f32; 4] = [30.0, 20.0, 15.0, 12.0];
/// What an alert needs of the window on each side, and above and beneath it, pixels.
const ALERT: [f32; 2] = [14.0, 31.0];
/// How far from the aircraft what is farther still stands, pixels, and what that is,
/// nautical miles.
const FARTHEST: (f32, f64) = (44.0, 6.0);
/// The traffic window stays away at a ground speed below this, knots.
const SLOW_KT: f64 = 30.0;

/// What the window is about.
enum About {
    Terrain(HazardAlert),
    Traffic,
}

/// The alert the page in sight does not show itself and the crew has not put away.
fn about(view: &View<'_>) -> Option<About> {
    let hazards = &view.suite.hazards;
    let shows = |page| view.state.split && view.state.page == page;
    let terrain = hazards
        .terrain
        .filter(|_| !hazards.terrain_silenced && !shows(Page::Terrain));
    if let Some(alert) = terrain {
        return Some(About::Terrain(alert));
    }
    let given = hazards.traffic_alert().is_some() && !hazards.traffic_silenced;
    (given && !shows(Page::Traffic) && leaves_room(view.suite)).then_some(About::Traffic)
}

/// Taxiing and on the approach the crew looks at other things.
fn leaves_room(suite: &Suite) -> bool {
    let moves = suite
        .sensed
        .gps
        .is_some_and(|fix| fix.ground_speed_kt >= SLOW_KT);
    moves && suite.fms.approach_guidance().is_none()
}

/// Draws the window in the lower left of `page` while there is an alert to show, over the
/// name in the bar. Touching it puts the window and the voice away.
pub(crate) fn draw(p: &mut Painter<'_>, view: &View<'_>, page: Rect) -> Result<(), GlassError> {
    let Some(about) = about(view) else {
        return Ok(());
    };
    let [w, h] = SIZE;
    let window = Rect::new(page.x + APART, page.bottom() - APART - h, w, h);
    let (head, inside) = window.inset(EDGE / 2.0).split_top(HEAD - EDGE / 2.0);
    p.pane(window);
    p.scene(|ui| {
        ui.canvas.rounded(window, CORNER, Some(Theme::WINDOW), None);
    })?;
    let (title, silence) = match about {
        About::Terrain(alert) => {
            ground(p, view, inside, alert)?;
            ("Terrain", AlertCommand::SilenceTerrain)
        }
        About::Traffic => {
            others(p, view.suite, inside)?;
            ("Traffic", AlertCommand::SilenceTraffic)
        }
    };
    p.scene(|ui| {
        ui.canvas.gloss(head, Theme::BUTTON_TOP, Theme::WINDOW);
        let at = pt(window.centre().x, window.y + TITLE_DOWN);
        ui.canvas
            .text(at, bold(PageCaps::LABEL, Theme::WHITE), title);
        ui.canvas
            .rounded(window, CORNER, None, Some((EDGE, Theme::EDGE)));
        ui.hit(window, Act::Send(Command::Alert(silence)));
    })
}

/// Red for a warning, yellow for a caution.
pub(super) const fn level_colour(level: AlertLevel) -> sim_glass::Rgba8 {
    match level {
        AlertLevel::Warning => Theme::RED,
        _ => Theme::YELLOW,
    }
}

/// The terrain round the aircraft, and where it threatens.
fn ground(
    p: &mut Painter<'_>,
    view: &View<'_>,
    inside: Rect,
    alert: HazardAlert,
) -> Result<(), GlassError> {
    let Some(fix) = view.suite.sensed.gps else {
        return Ok(());
    };
    let framing = Framing {
        rect: inside,
        range_nm: f64::from(inside.w / 2.0 / TERRAIN_MILE),
        ahead: false,
    };
    let middle = fix.at.moved(fix.track_deg, f64::from(AHEAD / TERRAIN_MILE));
    let map = chart_frame::looking_at(middle, fix.track_deg, framing);
    p.shade(
        inside,
        &layers::relief(view.suite, &map, &view.cache.window),
    )?;
    p.scene(|ui| {
        ui.clip(inside, |ui| {
            let own = map.project(fix.at.lat_deg, fix.at.lon_deg);
            rings(ui, inside, own, TERRAIN_MILE);
            if let Some(at) = alert.at {
                let place = map.project(at.lat_deg, at.lon_deg);
                terrain::cross(ui.canvas, place, level_colour(alert.level));
            }
            layers::ownship(ui.canvas, view.suite, &map);
        });
    })
}

/// A ring at each whole mile round `centre`, as far as `inside` goes.
fn rings(ui: &mut Ui<'_, '_, Act>, inside: Rect, centre: Point, mile: f32) {
    let across = (centre.x - inside.x).max(inside.right() - centre.x);
    let along = (centre.y - inside.y).max(inside.bottom() - centre.y);
    let mut radius = mile;
    while radius < across.hypot(along) {
        traffic::dashed_ring(ui.canvas, centre, radius);
        radius += mile;
    }
}

/// How far from the middle of `inside` the traffic is shown, pixels, and what that is,
/// nautical miles.
fn reach(suite: &Suite, inside: Rect) -> (f32, f64) {
    let Some((nose_deg, _)) = traffic::nose(suite) else {
        return FARTHEST;
    };
    let [beside, above] = ALERT;
    let (half_w, half_h) = (inside.w / 2.0 - beside, inside.h / 2.0 - above);
    let tracks = suite.hazards.traffic.iter();
    let alerts: Vec<_> = tracks
        .filter(|track| track.threat == Threat::Alert)
        .collect();
    let in_sight = |mile: &f32| {
        alerts.iter().all(|track| {
            let angle = (track.bearing_deg - nose_deg).to_radians() as f32;
            let at = polar(pt(0.0, 0.0), track.distance_nm as f32 * mile, angle);
            at.x.abs() <= half_w && at.y.abs() <= half_h
        })
    };
    let mile = TRAFFIC_MILE.into_iter().find(in_sight);
    let corner = half_w.hypot(half_h);
    mile.map_or(FARTHEST, |mile| (corner, f64::from(corner / mile)))
}

/// The traffic round the aircraft, as far out as every one that threatens.
fn others(p: &mut Painter<'_>, suite: &Suite, inside: Rect) -> Result<(), GlassError> {
    let (radius, miles) = reach(suite, inside);
    let scope = traffic::Scope {
        centre: inside.centre(),
        radius,
        rings_nm: &[miles],
        idents: false,
        relative: false,
        chosen: None,
        ringed: false,
    };
    p.scene(|ui| {
        ui.clip(inside, |ui| {
            if suite.sensed.gps.is_some() {
                rings(ui, inside, scope.centre, radius / miles as f32);
            }
        })
    })?;
    scope.draw(p, suite, inside).map(|_| ())
}
