//! Map symbols.

mod answers;
mod configuration;
mod known;
mod menu;
mod pages;
mod setup;
mod spot;
mod tabs;
mod tools;

use sim_glass::{Canvas, Point, Rgba8, pt};

pub(crate) use sim3x_chart::symbols::{
    EDGE_PX, Ground, aircraft, edge, edge_colour, letters, line, ownship, square, triangle,
    user_symbol,
};

pub(crate) use answers::answer;
pub(crate) use known::{known, known_turned};
pub(crate) use pages::page;
pub(crate) use sim3x_flight_chart::main_course;
pub(crate) use spot::Spot;
pub(crate) use tabs::tab;
pub(crate) use tools::{Sign, picture, sign};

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
