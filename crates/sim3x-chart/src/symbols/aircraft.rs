//! The aircraft on a map.

use sim_glass::{Canvas, Point, Rgba8, Theme, pt};

/// The aircraft, its nose toward `clockwise_rad`.
pub fn ownship(c: &mut Canvas<'_>, at: Point, clockwise_rad: f32, size: f32) {
    aircraft(c, (at, size), clockwise_rad, Theme::WHITE);
}

/// How far its nose lies ahead of the place where it is drawn, in parts of its size.
pub const NOSE: f32 = 0.84;
/// Half the outline of the aircraft from its nose to its tail, in parts of half its span.
const AIRCRAFT: [(f32, f32); 12] = [
    (0.0, -NOSE),
    (0.07, -0.8),
    (0.1, -0.68),
    (0.11, -0.19),
    (1.0, -0.02),
    (1.0, 0.17),
    (0.2, 0.17),
    (0.2, 0.37),
    (0.05, 0.54),
    (0.05, 0.62),
    (0.4, 0.74),
    (0.4, 0.86),
];
/// From this size on the lines on its body are told apart, pixels.
const LINED_PX: f32 = 18.0;

/// The aircraft in a colour of its own.
pub fn aircraft(c: &mut Canvas<'_>, (at, size): (Point, f32), clockwise_rad: f32, colour: Rgba8) {
    let side = |mirror: f32| AIRCRAFT.map(|(x, y)| pt(mirror * x * size, y * size));
    let mut outline = side(1.0).to_vec();
    outline.push(pt(0.0, 0.78 * size));
    outline.extend(side(-1.0).into_iter().rev().take(AIRCRAFT.len() - 1));
    c.placed(at, clockwise_rad, |c| {
        c.edged_polygon(&outline, colour, 1.5, Theme::BLACK);
        if size < LINED_PX {
            return;
        }
        let faint = Theme::with_alpha(Theme::BLACK, 90);
        for side in [-0.1, 0.1] {
            let [from, to] = [-0.17, 0.17].map(|y| pt(side * size, y * size));
            c.line(from, to, 0.9, faint);
        }
        let spinner = -0.57 * size;
        let ends = [-0.1, 0.1].map(|x| pt(x * size, spinner));
        c.path(&ends, 1.0, Theme::with_alpha(Theme::BLACK, 190));
    });
}
