//! Map symbols.

mod answers;
mod chart;
mod configuration;
mod menu;
mod pages;
mod setup;
mod spot;
mod tabs;
mod tools;

use sim_glass::{Canvas, Point, Rgba8, Text, Theme, polar, pt};

pub(crate) use answers::answer;
pub(crate) use chart::{Ground, airport, known, known_turned, main_course, navaid, place, stroke};
pub(crate) use pages::page;
pub(crate) use spot::Spot;
pub(crate) use tabs::tab;
pub(crate) use tools::{Sign, picture, sign};

/// How wide the edge is that sets what is flown by off from the ground, on a map as in the
/// view ahead, pixels: the route, the gates and the flight path marker have to stand out from
/// every colour of ground. Light colours are lost on high ground without it, and the magenta
/// of the route on any. Only an edge as wide as this covers a whole pixel on either side
/// wherever a line lies between them.
pub(crate) const EDGE_PX: f32 = 2.0;
/// The dark edge round light letters, as wide as in the guide's full size figure of a map,
/// p. 142: round letters of every height there it is 2.2 to 2.4.
const RIM_PX: f32 = 2.2;
/// The light edge round the black letters of a white chart. The guide shows them without one
/// (p. 151); it is there for the shades of near ground, and a wide one would itself be lost
/// on the yellow.
const LIGHT_RIM_PX: f32 = 1.5;

/// The colour of the edge of what is drawn on a map in `colour`. Black is the ink of white
/// charts, over which the colours of near ground can lie.
pub(crate) fn edge_colour(colour: Rgba8) -> Rgba8 {
    if colour == Theme::BLACK {
        Theme::WHITE
    } else {
        Theme::BLACK
    }
}

/// The edge of a chain of lines `width` wide in `colour` on a map, to be drawn before them.
pub(crate) fn edge(c: &mut Canvas<'_>, points: &[Point], width: f32, colour: Rgba8) {
    c.path(points, width + 2.0 * EDGE_PX, edge_colour(colour));
}

/// A line on a map.
pub(crate) fn line(c: &mut Canvas<'_>, [from, to]: [Point; 2], width: f32, colour: Rgba8) {
    edge(c, &[from, to], width, colour);
    c.line(from, to, width, colour);
}

/// Letters on a map.
pub(crate) fn letters(c: &mut Canvas<'_>, at: Point, style: Text, text: &str) {
    let edge = edge_colour(style.colour);
    let wide = if edge == Theme::BLACK {
        RIM_PX
    } else {
        LIGHT_RIM_PX
    };
    c.rimmed_text(at, style, (wide, edge), text);
}

fn triangle(at: Point, half: f32) -> [Point; 3] {
    [0.0_f32, 120.0, 240.0].map(|deg| polar(at, half, deg.to_radians()))
}

fn square(at: Point, half: f32) -> [Point; 4] {
    [
        pt(at.x - half, at.y - half),
        pt(at.x + half, at.y - half),
        pt(at.x + half, at.y + half),
        pt(at.x - half, at.y + half),
    ]
}

/// The aircraft, its nose toward `clockwise_rad`.
pub(crate) fn ownship(c: &mut Canvas<'_>, at: Point, clockwise_rad: f32, size: f32) {
    aircraft(c, (at, size), clockwise_rad, Theme::WHITE);
}

/// Half the outline of the aircraft from its nose to its tail, in parts of half its span.
const AIRCRAFT: [(f32, f32); 12] = [
    (0.0, -0.84),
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
pub(crate) fn aircraft(
    c: &mut Canvas<'_>,
    (at, size): (Point, f32),
    clockwise_rad: f32,
    colour: Rgba8,
) {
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

/// A tower seen from the side: its foot at `foot`, `high` pixels tall and leaning by
/// `leaning_rad` with the horizon, with rays at the top when it is lighted.
pub(crate) fn tower(
    c: &mut Canvas<'_>,
    foot: Point,
    high: f32,
    leaning_rad: f32,
    colour: Rgba8,
    lighted: bool,
) {
    let half = (high * 0.28).clamp(3.0, 14.0);
    c.placed(foot, -leaning_rad, |c| {
        let shape = [pt(-half, 0.0), pt(0.0, -high), pt(half, 0.0)];
        let ray =
            |[x, y]: [f32; 2], [to_x, to_y]: [f32; 2]| [pt(x, y - high), pt(to_x, to_y - high)];
        let rays = [
            ray([0.0, -2.0], [0.0, -6.0]),
            ray([-2.0, -1.2], [-5.0, -3.0]),
            ray([2.0, -1.2], [5.0, -3.0]),
            ray([-2.0, 0.4], [-5.5, 1.0]),
            ray([2.0, 0.4], [5.5, 1.0]),
        ];
        let rays = rays.iter().filter(|_| lighted);
        edge(c, &shape, 2.0, colour);
        for ray in rays.clone() {
            edge(c, ray, 1.5, colour);
        }
        c.path(&shape, 2.0, colour);
        c.disc(pt(0.0, -1.0), 2.0, colour);
        for ray in rays {
            c.path(ray, 1.5, colour);
        }
    });
}
