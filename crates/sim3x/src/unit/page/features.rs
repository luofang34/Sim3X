//! The pointer on the map, and what is known of the thing it points at.

mod found;
mod lit;
mod strip;
mod surface;

use sim_glass::{ButtonLook, Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::NavPoint;
use sim3x_avionics::suite::hazards::TrafficTrack;

use super::super::View;
use super::super::act::{Act, MapAct};
use super::super::detail::Shows;
use super::super::forms;
use super::super::pad::place::unnamed;
use super::super::painter::SCREEN;
use super::super::style::bold;
use super::super::symbols::Ground;
use super::chart_frame::{MEASURED, patterned};
use super::picking;

use found::Feature;
pub(crate) use found::inside;

/// Size of the button that sets the place a distance is measured from.
const REFERENCE: [f32; 2] = [87.0, 94.0];

/// How much of the foot of a map `wide` pixels wide is taken while something is looked at
/// or looked for.
pub(super) fn strip_h(view: &View<'_>, wide: f32) -> f32 {
    if view.state.picking.is_some() {
        picking::STRIP_H
    } else if view.state.map.points() {
        strip::height(wide)
    } else {
        0.0
    }
}

/// The same at the left, where a button stands on the strip while a distance is measured.
pub(super) fn left_h(view: &View<'_>, wide: f32) -> f32 {
    let [_, button] = REFERENCE;
    let on_strip = if view.state.map.measuring {
        button + 8.0
    } else {
        0.0
    };
    strip_h(view, wide) + on_strip
}

/// The pointer and what it points at.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, map: &MapProjection) {
    let look = &view.state.map;
    // The pointer stands on the aircraft until the pilot moves it.
    let here = view.suite.sensed.gps.map(|fix| fix.at);
    let Some(at) = look.cursor.or(here.filter(|_| look.measuring)) else {
        return;
    };
    let features = found::found(view, map, at);
    let feature = features.get(chosen(view, features.len()));
    // The pointer stands on what it found.
    let on = feature.and_then(Feature::at).unwrap_or(at);
    let place = |at: LatLon| map.project(at.lat_deg, at.lon_deg);
    let pointer = place(on);
    let ground = Shows::on(view, map).ground();
    if let Some(from) = look.measured_from {
        measured(ui.canvas, [place(from), pointer], ground);
    }
    let clear = lit::draw(ui.canvas, view, map, (feature, pointer));
    let (_, foot) = map.rect.split_bottom(strip::height(map.rect.w));
    let start = look.measured_from.or(here);
    strip::draw(ui, view, foot, (feature, features.len() > 1), (start, on));
    if look.measuring {
        let [w, h] = REFERENCE;
        let button = Rect::new(foot.x + 4.0, foot.y - h - 4.0, w, h);
        reference(ui, button, on);
    }
    // Zooming can leave the pointer beside the map.
    let shown = feature.filter(|_| map.rect.contains(pointer));
    if let Some(feature) = shown {
        let told = (feature.lines(), feature.sells_fuel(view));
        balloon(ui, map.rect, (pointer, clear), &told);
    }
}

/// The waypoints at a place on the map, the nearest first.
pub(crate) fn waypoints_at(view: &View<'_>, map: &MapProjection, at: LatLon) -> Vec<NavPoint> {
    let there = found::found(view, map, at).into_iter();
    let points = there.filter_map(|feature| match feature {
        Feature::Point(point) => Some(point.clone()),
        _ => None,
    });
    points.collect()
}

/// The waypoint the pointer is on: of several things there the one being looked at first,
/// and of a bare place a waypoint made there.
pub(crate) fn pointed(view: &View<'_>, map: &MapProjection) -> Option<NavPoint> {
    let at = view.state.map.cursor?;
    let mut there = found::found(view, map, at);
    let first = chosen(view, there.len()).min(there.len());
    there.rotate_left(first);
    let point = there.into_iter().find_map(|feature| match feature {
        Feature::Point(point) => Some(point.clone()),
        _ => None,
    });
    Some(point.unwrap_or_else(|| unnamed(at, view.db)))
}

/// The aircraft that is looked at.
pub(super) fn traffic_at<'a>(view: &View<'a>, map: &MapProjection) -> Option<&'a TrafficTrack> {
    let there = found::found(view, map, view.state.map.cursor?);
    match there.get(chosen(view, there.len())) {
        Some(Feature::Traffic(track)) => Some(track),
        _ => None,
    }
}

/// Which of `count` things at the pointer is looked at.
fn chosen(view: &View<'_>, count: usize) -> usize {
    let count = i32::try_from(count).unwrap_or(1).max(1);
    usize::try_from(view.state.map.feature.rem_euclid(count)).unwrap_or(0)
}

/// The dashed line between the two points a distance is measured between.
fn measured(c: &mut Canvas<'_>, ends: [Point; 2], ground: Ground) {
    c.path(&ends, 4.0, ground.edge());
    patterned(c, SCREEN, &ends, MEASURED, 2.0, ground.ink());
}

/// The button that measures from the place of the pointer.
fn reference(ui: &mut Ui<'_, '_, Act>, button: Rect, on: LatLon) {
    const PIN: Rgba8 = Rgba8::rgb(96, 186, 236);
    ui.button_body(button, ButtonLook::default());
    let at = pt(button.centre().x, button.y + 38.0);
    ui.canvas.placed(at, 1.1, |c| {
        c.line(pt(0.0, 2.0), pt(0.0, 13.0), 1.8, Theme::LABEL);
        c.line(pt(-7.0, 2.0), pt(7.0, 2.0), 3.0, PIN);
        c.fill(Rect::centred(pt(0.0, -4.0), 7.0, 10.0), PIN);
        c.line(pt(-6.0, -10.0), pt(6.0, -10.0), 3.0, PIN);
    });
    let words = pt(button.centre().x, button.bottom() - 18.0);
    ui.canvas
        .text(words, bold(PageCaps::ROW, Theme::WHITE), "Set Ref");
    ui.hit(button, Act::Map(MapAct::Reference(on)));
}

/// Blue of the sign for fuel.
const FUEL: Rgba8 = Rgba8::rgb(48, 120, 240);

/// A fuel pump, `half` half its height: the pump on its foot, and the hose at its side.
fn fuel_pump(c: &mut Canvas<'_>, at: Point, half: f32) {
    let place = |x: f32, y: f32| pt(at.x + x * half, at.y + y * half);
    c.fill(
        Rect::centred(place(-0.2, -0.1), half * 1.1, half * 1.8),
        FUEL,
    );
    c.fill(
        Rect::centred(place(-0.2, 0.9), half * 1.5, half * 0.3),
        FUEL,
    );
    c.fill(
        Rect::centred(place(-0.2, -0.5), half * 0.6, half * 0.5),
        Theme::WHITE,
    );
    let hose = [
        place(0.35, 0.1),
        place(0.7, 0.1),
        place(0.7, 0.7),
        place(1.0, 0.7),
        place(1.0, -0.4),
        place(0.7, -0.8),
    ];
    c.path(&hose, 1.2, FUEL);
}

/// The white box with what is known of the feature, `clear` pixels over the pointer: its lines,
/// and beneath them the sign for fuel where that is sold.
fn balloon(
    ui: &mut Ui<'_, '_, Act>,
    rect: Rect,
    (pointer, clear): (Point, f32),
    (lines, fuel): &(Vec<String>, bool),
) {
    /// From one line to the next, and what the first and the last have besides.
    const LINE: f32 = 20.0;
    const ROUND: f32 = 1.0;
    /// Left and right of the longest line.
    const ASIDE: f32 = 5.5;
    /// The longest line, and what the keys of the map take at its side.
    const LONGEST: f32 = 275.0;
    const KEYS: f32 = 52.0;
    let style = bold(PageCaps::LABEL, Theme::BLACK);
    let longest = LONGEST.min(rect.w - 2.0 * (KEYS + ASIDE));
    let mut text = Vec::new();
    for line in lines {
        text.extend(forms::wrapped(ui, style, longest, line));
    }
    text.truncate(8);
    let rows = text.len() + usize::from(*fuel);
    let widths = text.iter().map(|line| ui.canvas.width(style, line));
    let wide = widths.fold(0.0, f32::max).min(longest) + 2.0 * ASIDE;
    let tall = rows as f32 * LINE + 2.0 * ROUND;
    let x = (pointer.x - wide / 2.0).clamp(rect.x + KEYS, rect.right() - wide - KEYS);
    let above = pointer.y - tall - clear;
    let y = if above > rect.y + 4.0 {
        above
    } else {
        pointer.y + clear
    };
    let plate = Rect::new(x, y, wide, tall);
    ui.canvas.fill(plate, Theme::WHITE);
    ui.canvas.frame(plate, 1.0, Theme::BLACK);
    let row = |index: usize| {
        let down = ROUND + (index as f32 + 0.5) * LINE;
        pt(plate.centre().x, plate.y + down)
    };
    for (index, line) in text.iter().enumerate() {
        ui.canvas.text_fitted(row(index), style, longest, line);
    }
    if *fuel {
        fuel_pump(ui.canvas, row(text.len()), 7.5);
    }
}
