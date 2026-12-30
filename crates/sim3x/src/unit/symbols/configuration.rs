//! The signs of the configuration mode.

use std::f32::consts::PI;

use sim_glass::{Canvas, Rgba8, Theme};

use super::spot::Spot;

const PLATE: Rgba8 = Rgba8::rgb(28, 32, 36);
const ROUND: Rgba8 = Rgba8::rgb(112, 118, 122);
const MARKS: Rgba8 = Rgba8::rgb(56, 150, 172);
const RING: Rgba8 = Rgba8::rgb(206, 108, 70);
const TRACE: Rgba8 = Rgba8::rgb(20, 190, 40);
/// The part of the trace that is about to be drawn anew.
const FADED: Rgba8 = Rgba8::rgb(8, 92, 22);
const BLUE: [Rgba8; 2] = [Rgba8::rgb(128, 208, 236), Rgba8::rgb(52, 132, 196)];

/// A scope with the trace of what is measured.
pub(super) fn scope(c: &mut Canvas<'_>, spot: Spot) {
    let rim = [
        [-30.0, -30.0],
        [30.0, -30.0],
        [30.0, 30.0],
        [-30.0, 30.0],
        [-30.0, -30.0],
    ];
    spot.plate(c, PLATE, [-30.0, -30.0, 30.0, 30.0]);
    spot.line(c, (1.4, ROUND), rim);
    // They stand in the corners that the round screen leaves.
    for row in 0..3_u8 {
        let y = 15.0 + f32::from(row) * 4.3;
        for column in 0..5_u8 {
            let x = 26.0 - f32::from(column) * 5.4;
            for [side, half] in [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]] {
                let mark = [[side * x, half * y], [side * (x - 3.6), half * y]];
                spot.line(c, (1.2, MARKS), mark);
            }
        }
    }
    spot.disc(c, Theme::BLACK, [0.0, 0.0, 26.0]);
    for start in [0.0, 180.0] {
        spot.arc(c, (1.4, RING), [0.0, 0.0, 26.0], [start, 180.0]);
    }
    let old = [
        [2.0, 3.3],
        [5.3, 3.3],
        [8.3, -7.7],
        [13.0, 15.0],
        [18.3, -14.3],
        [21.0, 3.3],
        [25.0, 3.3],
    ];
    spot.line(c, (1.2, FADED), old);
    let new = [
        [-25.0, 3.3],
        [-22.7, 3.3],
        [-18.0, -9.7],
        [-12.3, 15.0],
        [-6.3, -14.3],
        [-3.0, 3.3],
        [2.0, 3.3],
    ];
    spot.line(c, (1.4, TRACE), new);
    spot.disc(c, Rgba8::rgb(150, 250, 110), [2.0, 3.3, 2.0]);
}

/// An arrow that turns back on itself.
pub(super) fn back(c: &mut Canvas<'_>, spot: Spot) {
    let [light, dark] = BLUE;
    // The band is wider where it is nearer, half round from its tail to its head.
    let along = |part: f32, side: f32| {
        let turned = PI * (0.62 - 1.24 * part);
        let half = 4.8 + 1.2 * (1.0 - part);
        let [across, down] = [15.5 + side * half, 9.4 + side * half];
        [-0.5 + turned.cos() * across, 2.0 + turned.sin() * down]
    };
    const PARTS: u8 = 14;
    for part in 0..PARTS {
        let [from, to] = [part, part + 1].map(|at| f32::from(at) / f32::from(PARTS));
        let shape = [
            along(from, -1.0),
            along(from, 1.0),
            along(to, 1.0),
            along(to, -1.0),
        ];
        spot.fill(c, Theme::mix(dark, light, from), shape);
    }
    let head = [[-24.0, -1.0], [-11.4, -16.0], [-4.0, 2.4]];
    spot.fill(c, light, head);
}
