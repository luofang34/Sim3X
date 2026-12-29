//! The alerts that stand over the attitude: terrain, traffic, what the autopilot cannot
//! do, and what the standby instrument disagrees about.

use sim_glass::{FlightCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::sensed::GpsFix;
use sim3x_avionics::suite::afcs::SpeedLimit;
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::hazards::HazardKind;

use super::super::act::Act;
use super::super::notice::ADVISED_PX;
use super::super::style::{flash, flight};
use super::eye::Eye;
use super::{Layout, Scene, rounds};

/// Seconds the word of a traffic alert flashes.
const TRAFFIC_FLASHES_S: f64 = 5.0;
/// Where the words for terrain and for traffic stand beside the middle, pixels: beside a
/// page, and on the full screen.
const BESIDE_PX: [[f32; 2]; 2] = [[-87.0, 75.0], [-103.0, 100.5]];
/// Height of a line of what is compared.
const LINE_PX: f32 = 17.0;

pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, eye: Option<&Eye>) {
    terrain(ui, scene, eye);
    traffic(ui, scene, eye);
    speed_limit(ui, scene);
    trim(ui, scene);
    trim_failed(ui, scene);
    comparator(ui, scene);
}

/// Which way to look for something that is not in view: left when negative.
fn beyond(scene: &Scene<'_>, eye: &Eye, bearing_true: f64, nm: f64, above_ft: f64) -> f64 {
    let right = eye.right_deg(bearing_true);
    let seen = eye.sight(right, Eye::up_deg(nm, above_ft));
    if seen.is_some_and(|at| scene.at.area.contains(at)) {
        0.0
    } else {
        right
    }
}

/// A plate with a word, and an arrow at the side to look to.
pub(super) fn plate(
    ui: &mut Ui<'_, '_, Act>,
    at: Rect,
    [ground, ink]: [Rgba8; 2],
    word: &str,
    toward: f64,
) {
    ui.canvas.fill(at, ground);
    let side = toward.signum() as f32;
    let middle = at.centre();
    ui.canvas.text(middle, flight(FlightCaps::LABEL, ink), word);
    if toward != 0.0 {
        let tip = pt(middle.x + side * (at.w / 2.0 - 5.0), middle.y);
        arrow(ui, tip, pt(side, 0.0), ink);
    }
}

/// An arrow whose tip is at `tip` and that points along `way`.
fn arrow(ui: &mut Ui<'_, '_, Act>, tip: Point, way: Point, colour: Rgba8) {
    let along = |back: f32, aside: f32| {
        pt(
            tip.x - way.x * back - way.y * aside,
            tip.y - way.y * back + way.x * aside,
        )
    };
    ui.canvas
        .line(along(5.0, 0.0), along(12.7, 0.0), 5.0, colour);
    ui.canvas
        .polygon(&[tip, along(7.0, 6.0), along(7.0, -6.0)], colour);
}

fn beside_px(scene: &Scene<'_>) -> [f32; 2] {
    let [beside_a_page, full] = BESIDE_PX;
    if scene.at.wide { full } else { beside_a_page }
}

/// Upper left: what the ground or an obstacle threatens, or that nothing watches them.
fn terrain(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, eye: Option<&Eye>) {
    let [left, _] = beside_px(scene);
    let centre = scene.at.centre;
    let at = Rect::centred(pt(centre.x + left, scene.at.area.y + 44.0), 120.0, 18.0);
    let Some(alert) = scene.suite.hazards.terrain else {
        if let Some(word) = unwatched(scene) {
            plate(ui, at, [Theme::BLACK, Theme::YELLOW], word, 0.0);
        }
        return;
    };
    let colours = if alert.level == AlertLevel::Warning {
        [Theme::RED, Theme::WHITE]
    } else {
        [Theme::YELLOW, Theme::BLACK]
    };
    let word = match alert.kind {
        HazardKind::Obstacle => "OBSTACLE",
        HazardKind::Terrain | HazardKind::DescentRate => "TERRAIN",
    };
    let toward = alert.at.zip(eye).map_or(0.0, |(place, eye)| {
        let ground = scene.db.terrain_ft(place).unwrap_or(eye.altitude_ft);
        look_to(scene, eye, place, ground)
    });
    plate(ui, at, colours, word, toward);
}

/// Why nothing watches the ground. What is aboard of it cannot be read right, or the position is
/// lost: both are one word in 02472-02r10#tab-5-12. A position without an altitude is as good as
/// none here. The other word is our own, for a position where the height of the ground beneath or
/// ahead is not known.
fn unwatched(scene: &Scene<'_>) -> Option<&'static str> {
    let sensed = &scene.suite.sensed;
    let watched = |fix: &GpsFix| fix.altitude_ft.is_some() && !sensed.terrain_failed;
    let Some(fix) = sensed.gps.filter(watched) else {
        return Some("TAWS FAIL");
    };
    let unknown = scene.db.terrain_ft(fix.at).is_none() || scene.suite.hazards.uncharted_ahead;
    unknown.then_some("TAWS N/A")
}

fn look_to(scene: &Scene<'_>, eye: &Eye, place: LatLon, altitude_ft: f64) -> f64 {
    let (bearing, nm) = (eye.at.course_deg(place), eye.at.distance_nm(place));
    beyond(scene, eye, bearing, nm, altitude_ft - eye.altitude_ft)
}

/// Upper right: traffic that is dangerously near. The word flashes first and then stays.
fn traffic(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, eye: Option<&Eye>) {
    let Some(track) = scene.suite.hazards.traffic_alert() else {
        return;
    };
    let since = scene.traffic_since_s.map_or(0.0, |at| scene.now_s - at);
    if since < TRAFFIC_FLASHES_S && !flash(scene.now_s) {
        return;
    }
    let [_, right] = beside_px(scene);
    let centre = scene.at.centre;
    let at = Rect::centred(pt(centre.x + right, scene.at.area.y + 44.0), 104.0, 18.0);
    let toward = eye.map_or(0.0, |eye| {
        let above = track.above_ft.unwrap_or(0.0);
        beyond(scene, eye, track.bearing_deg, track.distance_nm, above)
    });
    plate(ui, at, [Theme::YELLOW, Theme::BLACK], "TRAFFIC", toward);
}

/// Which way the pilot must trim for the autopilot, up when positive.
fn trim_needed(suite: &Suite) -> Option<f32> {
    let effort = suite.sensed.servos.pitch_effort;
    let told = suite.afcs.is_engaged() && effort.abs() > 0.8;
    told.then(|| effort.signum() as f32)
}

/// The electric trim is lost: left of the top of the roll scale, where figure 5-5 of
/// 190-02472-02 has it. The plate is wider than there, for our letters.
fn trim_failed(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    if !scene.suite.sensed.servos.trim_failed {
        return;
    }
    let centre = scene.at.centre;
    let at = Rect::centred(pt(centre.x - 93.5, centre.y - 132.0), 54.0, 18.0);
    plate(ui, at, [Theme::RED, Theme::WHITE], "PTRIM", 0.0);
    ui.canvas.frame(at.inset(0.5), 1.0, Theme::WHITE);
}

/// The speed that keeps the director from what it was asked to fly, over the head of the
/// airspeed tape: 190-02291-02, section 7, and 190-01754-00, figure 10-8. Its height,
/// and that it flashes, are assumed.
fn speed_limit(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let limit = scene.suite.afcs.shown().speed.beyond;
    let Some(limit) = limit.filter(|_| flash(scene.now_s)) else {
        return;
    };
    let text = match limit {
        SpeedLimit::Slowest => "MIN SPEED",
        SpeedLimit::Fastest => "MAX SPEED",
    };
    let tape = if scene.round_gauges() {
        rounds::airspeed_tape(scene)
    } else {
        scene.at.airspeed
    };
    let (plate, _) = tape.split_top(22.0);
    ui.canvas.fill(plate, Theme::YELLOW);
    let style = flight(FlightCaps::VALUE, Theme::BLACK);
    ui.canvas
        .text_fitted(plate.centre(), style, plate.w - 4.0, text);
}

/// The trim the autopilot asks the pilot for.
fn trim(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let Some(up) = trim_needed(scene.suite) else {
        return;
    };
    let centre = scene.at.centre;
    let plate = Rect::centred(pt(centre.x, centre.y + 78.0), 143.0, 22.0);
    ui.canvas.fill(plate, Theme::YELLOW);
    let word = if up > 0.0 { "TRIM UP" } else { "TRIM DOWN" };
    let middle = plate.centre();
    ui.canvas
        .text(middle, flight(FlightCaps::VALUE, Theme::BLACK), word);
    for side in [-1.0_f32, 1.0] {
        let tip = pt(middle.x + side * 60.0, middle.y - up * 7.0);
        arrow(ui, tip, pt(0.0, -up), Theme::BLACK);
    }
}

/// What the standby instrument contradicts, and what cannot be compared.
fn compared(suite: &Suite) -> Vec<(String, Rgba8)> {
    let contradicted = suite.status.miscompares.iter();
    let contradicted = contradicted.map(|name| (format!("{name} MISCOMP"), Theme::YELLOW));
    let alone = suite.status.uncompared.iter();
    let alone = alone.map(|name| (format!("{name} NO COMP"), Theme::WHITE));
    contradicted.chain(alone).collect()
}

/// Where the comparison stands at the lower right, while there is one.
pub(super) fn comparator_window(suite: &Suite, at: &Layout) -> Option<Rect> {
    let lines = suite.status.miscompares.len() + suite.status.uncompared.len();
    let height = lines as f32 * LINE_PX + 8.0;
    // On the whole screen a new message stands beneath it, or the window of an inset.
    let foot = match at.right_inset(suite) {
        Some(inset) => inset.y - 4.0,
        None if at.wide => at.area.bottom() - ADVISED_PX,
        None => at.area.bottom() - 34.0,
    };
    let window = Rect::new(at.area.right() - 134.0, foot - height, 128.0, height);
    (lines > 0).then_some(window)
}

/// Lower right: what the standby instrument has to say.
fn comparator(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let Some(window) = comparator_window(scene.suite, &scene.at) else {
        return;
    };
    ui.canvas.fill(window, Theme::BLACK);
    ui.canvas.frame(window, 1.5, Theme::EDGE);
    for (index, (text, colour)) in compared(scene.suite).iter().enumerate() {
        let y = window.y + 4.0 + (index as f32 + 0.5) * LINE_PX;
        let style = flight(FlightCaps::LABEL, *colour).left();
        let at = pt(window.x + 7.0, y);
        ui.canvas.text_fitted(at, style, window.w - 12.0, text);
    }
}
