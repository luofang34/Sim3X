//! The runways of the airports near, as the database has them.

use sim_glass::{Point, Rgba8, Theme, Ui, pt};

use sim3x_avionics::earth::{FEET_PER_NM, wrap_180};
use sim3x_avionics::navdata::{Runway, RunwayEnd};

use super::super::super::act::Act;
use super::super::super::style::bold;
use super::super::Scene;
use super::super::eye::Eye;

/// Airports whose runways are drawn, and how near they must be, nautical miles.
const AIRPORTS: usize = 5;
const SEEN_NM: f64 = 10.0;
/// Numbers are drawn from here on in, nautical miles.
const DETAIL_NM: f64 = 3.0;
/// Runways within this of the heading are white, degrees.
const ALIGNED_DEG: f64 = 45.0;
/// Pieces a runway's edges are drawn in, so that what is behind can be left out.
const PIECES: u8 = 16;
/// The part of the runway's width that its number takes, and of what shows of its length that
/// the number takes at most.
const NUMBER_WIDE: f32 = 0.87;
const NUMBER_TALL: f32 = 0.6;
/// The least and the greatest height of a number, pixels.
const NUMBER_PX: [f32; 2] = [5.0, 40.0];
/// A runway this wide on the screen shows its centre line, pixels.
const CENTRE_LINE_PX: f32 = 40.0;

pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, eye: &Eye) {
    let near = scene.cache.airports.iter();
    let near = near.filter(|airport| eye.at.distance_nm(airport.point.at) < SEEN_NM);
    for airport in near.take(AIRPORTS).collect::<Vec<_>>().into_iter().rev() {
        for runway in &airport.runways {
            strip(ui, scene, eye, (&airport.point.ident, runway));
        }
    }
}

/// The end of the `runway` of `airport` the approach in the plan leads to.
fn approached<'a>(
    scene: &Scene<'_>,
    (airport, runway): (&str, &'a Runway),
) -> Option<&'a RunwayEnd> {
    let approach = scene.suite.fms.approach()?;
    let mut ends = runway.ends.iter();
    ends.find(|end| approach.leads_to(airport, end))
}

/// The edges of a strip along `runway`, `half_ft` to each side of its middle: those parts
/// of them that lie ahead, the left edge and then the right one back.
fn edges(eye: &Eye, runway: &Runway, half_ft: f64) -> Vec<Point> {
    let [from, to] = &runway.ends;
    let long = from.threshold.distance_nm(to.threshold);
    let course = from.threshold.course_deg(to.threshold);
    let side = |sign: f64| {
        (0..=PIECES).filter_map(move |piece| {
            let share = f64::from(piece) / f64::from(PIECES);
            let middle = from.threshold.moved(course, long * share);
            let at = middle.moved(course + 90.0 * sign, half_ft / FEET_PER_NM);
            let ground = from.elevation_ft + (to.elevation_ft - from.elevation_ft) * share;
            eye.place(at, ground)
        })
    };
    let mut outline: Vec<Point> = side(-1.0).collect();
    let right: Vec<Point> = side(1.0).collect();
    outline.extend(right.into_iter().rev());
    outline
}

fn strip(
    ui: &mut Ui<'_, '_, Act>,
    scene: &Scene<'_>,
    eye: &Eye,
    (airport, runway): (&str, &Runway),
) {
    let half_ft = runway.width_ft.max(50.0) / 2.0;
    let outline = edges(eye, runway, half_ft);
    let view = scene.at.area.inset(-200.0);
    if outline.len() < 4 || !outline.iter().any(|at| view.contains(*at)) {
        return;
    }
    let approached = approached(scene, (airport, runway));
    let aligned = runway.ends.iter().any(|end| {
        let off = eye.right_deg(end.course_deg);
        wrap_180(off).abs() <= ALIGNED_DEG
    });
    let (body, edge) = match (approached, aligned) {
        (Some(_), _) => (Rgba8::rgb(112, 116, 120), Theme::WHITE),
        (None, true) => (Rgba8::rgb(58, 60, 64), Theme::WHITE),
        (None, false) => (Rgba8::rgb(58, 60, 64), Rgba8::rgb(138, 142, 146)),
    };
    // The box round the runway of the approach is its own edge, bolder than that of others.
    let wide = if approached.is_some() { 1.5 } else { 1.0 };
    ui.canvas.polygon(&outline, body);
    ui.canvas.outline(&outline, wide, edge);
    for (end, far) in runway.ends.iter().zip(runway.ends.iter().rev()) {
        // Only the numbers of the end being flown to can be read.
        if eye.right_deg(end.course_deg).abs() < 90.0
            && eye.at.distance_nm(end.threshold) < DETAIL_NM
        {
            markings(ui, eye, end, far, half_ft);
        }
    }
}

/// The number at the threshold, upright and nearly as wide as the runway, and the broken line
/// down the middle.
fn markings(ui: &mut Ui<'_, '_, Act>, eye: &Eye, end: &RunwayEnd, far: &RunwayEnd, half_ft: f64) {
    let course = end.threshold.course_deg(far.threshold);
    let side = |sign: f64| {
        let at = end
            .threshold
            .moved(course + 90.0 * sign, half_ft / FEET_PER_NM);
        eye.place(at, end.elevation_ft)
    };
    let (Some(left), Some(right)) = (side(-1.0), side(1.0)) else {
        return;
    };
    let wide = (right.x - left.x).hypot(right.y - left.y);
    if wide > CENTRE_LINE_PX {
        centre_line(ui, eye, [end, far]);
    }
    let Some(beyond) = eye.place(far.threshold, far.elevation_ft) else {
        return;
    };
    let middle = pt((left.x + right.x) / 2.0, (left.y + right.y) / 2.0);
    let long = (beyond.x - middle.x).hypot(beyond.y - middle.y);
    let [least, most] = NUMBER_PX;
    let of_one = ui.canvas.width(bold(most, Theme::WHITE), &end.ident) / most;
    let size = (wide * NUMBER_WIDE / of_one)
        .min(long * NUMBER_TALL)
        .min(most);
    if size < least {
        return;
    }
    let turned = (right.y - left.y).atan2(right.x - left.x);
    ui.canvas.placed(middle, turned, |c| {
        let above = pt(0.0, -size / 2.0 - 1.5);
        c.text(above, bold(size, Theme::WHITE), &end.ident);
    });
}

/// The broken line down the middle of a runway from beyond the number at the first of its
/// `ends`.
fn centre_line(ui: &mut Ui<'_, '_, Act>, eye: &Eye, [end, far]: [&RunwayEnd; 2]) {
    let long = end.threshold.distance_nm(far.threshold);
    let course = end.threshold.course_deg(far.threshold);
    let along = |nm: f64| {
        let share = nm / long.max(0.01);
        let ground = end.elevation_ft + (far.elevation_ft - end.elevation_ft) * share;
        eye.place(end.threshold.moved(course, nm), ground)
    };
    let first = 700.0 / FEET_PER_NM;
    let dash = (long - first).max(0.0) / 16.0;
    for index in 0..16_u8 {
        let from = first + f64::from(index) * dash;
        if let (Some(a), Some(b)) = (along(from), along(from + dash * 0.6)) {
            ui.canvas.line(a, b, 1.5, Theme::WHITE);
        }
    }
}
