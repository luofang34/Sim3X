//! The accelerometer that takes the compass's place at unusual loads.

use sim_glass::{Canvas, FlightCaps, GroupId, Point, Rect, Rgba8, Theme, Ui, polar, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::LoadDial;

use super::super::act::Act;
use super::super::style::flight;
use super::hsi::{GROUND, RADIUS, mark};

/// Length of the small marks and width of the bands under them, pixels.
const SMALL: f32 = 13.5;
/// Length of the marks with a figure and of the coloured lines, pixels.
const LARGE: f32 = 27.5;

/// The direction of `g` on `dial`, where the load of level flight points left. The ends of
/// the scale are as far apart as two loads a g from each other.
pub(super) fn angle(dial: &LoadDial, g: f64) -> f32 {
    let [least, most] = dial.scale_g;
    let deg_per_g = 360.0 / (most - least + 1.0);
    let from_level = g.clamp(least, most) - 1.0;
    (from_level * deg_per_g - 90.0).to_radians() as f32
}

/// Draws the dial on the present layer; touching it does `touched`.
pub(super) fn draw(
    ui: &mut Ui<'_, '_, Act>,
    suite: &Suite,
    centre: Point,
    radius: f32,
    touched: Act,
) {
    let Some(dial) = &suite.aircraft.load_dial else {
        return;
    };
    // A window beside the compass has room for a smaller dial only.
    let part = radius / RADIUS;
    ui.canvas.disc(centre, radius, GROUND);
    for ([from, to], colour) in bands(dial) {
        let wide = SMALL * part;
        let start = angle(dial, from);
        let along = [start, angle(dial, to) - start];
        let middle = radius - 1.0 - wide / 2.0;
        ui.canvas.arc(centre, middle, along, wide, colour);
    }
    scale(ui, dial, centre, radius);
    if let Some(recorded) = suite.flight.g_extremes {
        for g in recorded {
            ui.canvas.placed(centre, angle(dial, g), |c| {
                let (tip, base, half) = (-123.0 * part, -136.0 * part, 7.0 * part);
                let extreme = [pt(0.0, tip), pt(half, base), pt(-half, base)];
                c.edged_polygon(&extreme, Theme::WHITE, 1.0, Theme::BLACK);
            });
        }
    }
    if let Some(attitude) = suite.sensed.attitude {
        let turned = angle(dial, attitude.normal_g);
        ui.canvas.placed(centre, turned, |c| hand(c, part));
    }
    ui.hit(Rect::centred(centre, radius * 1.8, radius * 1.8), touched);
}

/// The bands of the loads on `dial`: normal ones, those to take care with, and those that
/// must not be. A dial without lines has none.
pub(super) fn bands(dial: &LoadDial) -> Vec<([f64; 2], Rgba8)> {
    let Some([low, high]) = dial.yellow_g.or(dial.red_g) else {
        return Vec::new();
    };
    let [least, most] = dial.scale_g;
    let [never_below, never_above] = dial.red_g.unwrap_or(dial.scale_g);
    let mut bands = vec![
        ([least, never_below], Theme::RED),
        ([never_below, low], Theme::YELLOW),
        ([low, high], Theme::GREEN),
        ([high, never_above], Theme::YELLOW),
        ([never_above, most], Theme::RED),
    ];
    bands.retain(|([from, to], _)| from < to);
    bands
}

/// The marks and the figures of the scale, the coloured lines and the words.
fn scale(ui: &mut Ui<'_, '_, Act>, dial: &LoadDial, centre: Point, radius: f32) {
    let part = radius / RADIUS;
    let [figures, words] = if part > 0.9 {
        [FlightCaps::READOUT, FlightCaps::LABEL]
    } else {
        [FlightCaps::VALUE, FlightCaps::UNIT]
    };
    let outer = radius - 1.0;
    let [least, most] = dial.scale_g;
    let fifths = (least * 5.0).ceil() as i16..=(most * 5.0).floor() as i16;
    for fifth in fifths {
        let g = f64::from(fifth) / 5.0;
        if fifth % 5 != 0 {
            let along = [outer - SMALL * part, outer];
            mark(ui, centre, angle(dial, g), along, 1.2, Theme::WHITE);
            continue;
        }
        let along = [outer - LARGE * part, outer];
        mark(ui, centre, angle(dial, g), along, 3.3 * part, Theme::WHITE);
        let style = flight(figures, Theme::WHITE).of(GroupId::Dynamics);
        let at = polar(centre, 85.5 * part, angle(dial, g));
        ui.canvas.text(at, style, &format!("{g:.0}"));
    }
    for (lines, colour) in [(dial.yellow_g, Theme::YELLOW), (dial.red_g, Theme::RED)] {
        for g in lines.into_iter().flatten() {
            let along = [outer - LARGE * part, outer];
            mark(ui, centre, angle(dial, g), along, 3.3 * part, colour);
        }
    }
    let small = flight(words, Theme::WHITE);
    for (y, text) in [(-34.0, "G UNITS"), (34.0, "PRESS TO RESET")] {
        let at = pt(centre.x, centre.y + y * part);
        ui.canvas.text(at, small, text);
    }
}

/// The hand, up; it ends round a little behind the centre.
fn hand(c: &mut Canvas<'_>, part: f32) {
    let right = [(4.7, -103.0), (4.7, 1.0), (3.4, 4.0)];
    let left = right.iter().rev().map(|(x, y)| (-x, *y));
    let outline: Vec<_> = std::iter::once((0.0, -113.0))
        .chain(right)
        .chain(std::iter::once((0.0, 5.3)))
        .chain(left)
        .map(|(x, y): (f32, f32)| pt(x * part, y * part))
        .collect();
    c.edged_polygon(&outline, Theme::WHITE, 1.0, Theme::BLACK);
}
