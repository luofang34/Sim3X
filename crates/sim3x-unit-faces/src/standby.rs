//! The screen of the standby display: the flight instruments on one page, after the figures of
//! 190-01112-12 Rev. M, sec. 1.4 and 2.1. The figures are half as large as the screen.
//!
//! It shows what the unit has. What the guide has beside that needs another unit or a page of its
//! own and is not drawn: the true airspeed, the temperature, the vertical deviation indicator, and
//! the line of the flight guidance.
//!
//! The figures are printed, which dulls their colours. The plain ones are those of the display here;
//! the sky, the ground and the dark fields are as printed.

mod airspeed;
mod altitude;
mod attitude;
mod battery;
mod failed;
mod heading;
mod hsi;
mod hsi_nav;
mod symbol;
mod vertical;
mod window;

use avionics_scales::scales::{Mark, Marks};
use sim_glass::{Canvas, Point, Rect, Rgba8, Text, Theme, pt};
use sim3x_standby::{Horizon, Page, View};

use crate::faces::whole;

/// Its size, pixels.
pub const SCREEN: [u32; 2] = [640, 478];

/// The middle of the attitude, and of every scale beside it.
const CENTRE: Point = pt(320.0, 240.0);
/// The boxes at the foot of the tapes.
const FOOT: f32 = 438.0;
/// The tape of the airspeed.
const AIRSPEED: Rect = Rect::new(0.0, 0.0, 132.0, FOOT);
/// The tape of the altitude, with the vertical speed at its right.
const ALTITUDE: Rect = Rect::new(468.0, 0.0, 172.0, FOOT);
/// The strip of the heading.
const HEADING: Rect = Rect::new(132.0, 0.0, 336.0, 48.0);
/// What is left between them for the attitude.
const BETWEEN: Rect = Rect::new(132.0, 48.0, 336.0, 430.0);

/// The edge of a box.
const EDGE: Rgba8 = Rgba8::rgb(170, 170, 170);
/// Letters that are of less weight.
const DULL: Rgba8 = Theme::LABEL;

/// Draws the screen of a unit that is on.
pub(crate) fn draw(canvas: &mut Canvas<'_>, view: &View) {
    canvas.fill(whole(SCREEN), Theme::BLACK);
    if view.page == Page::Hsi {
        hsi::draw(canvas, view);
        if let Some(battery) = &view.battery {
            battery::draw(canvas, battery);
        }
        if view.message_is_lit {
            window::message_sign(canvas);
        }
        window::draw(canvas, view);
        return;
    }
    let attitude = view.horizon.attitude();
    if let Some(attitude) = &attitude {
        attitude::outside(canvas, BETWEEN, attitude, &attitude::BRIGHT);
        for tape in [AIRSPEED, ALTITUDE] {
            attitude::outside(canvas, tape, attitude, &attitude::DARK);
        }
        canvas.clipped(BETWEEN, |canvas| attitude::scales(canvas, attitude));
        symbol::slip(canvas, attitude);
        symbol::turn(canvas, attitude);
    }
    match &view.air {
        Some(air) => {
            airspeed::scale(canvas, view, air);
            altitude::scale(canvas, air, view.altitude_bug.as_ref());
            vertical::draw(canvas, air);
            symbol::aircraft(canvas);
            airspeed::pointer(canvas, view, air);
            altitude::pointer(canvas, air);
        }
        None => {
            symbol::aircraft(canvas);
            failed::airspeed(canvas);
            failed::altitude(canvas);
        }
    }
    match view.horizon {
        Horizon::Levelling => attitude::levelling(canvas),
        Horizon::Settling(_) => attitude::settling(canvas),
        Horizon::Steady(_) => {}
        Horizon::Failed => failed::attitude(canvas),
    }
    heading::draw(canvas, view);
    airspeed::ground_speed(canvas, view.ground.as_ref());
    altitude::setting(canvas, view.setting, view.setting_is_followed);
    if let Some(bug) = &view.altitude_bug {
        altitude::selected(canvas, bug);
    }
    if let Some(battery) = &view.battery {
        battery::draw(canvas, battery);
    }
    if view.message_is_lit {
        window::message_sign(canvas);
    }
    window::draw(canvas, view);
}

/// Marks of a scale at equal distances, from the lowest value that has one.
const fn marks(every: f32, from: Option<f32>) -> Marks<'static, ()> {
    Marks {
        rows: "",
        scale: (),
        mark: Mark::Major,
        every,
        from,
        to: None,
    }
}

/// A box with its edge within `rect`.
fn boxed(canvas: &mut Canvas<'_>, rect: Rect) {
    canvas.fill(rect, Theme::BLACK);
    canvas.frame(rect.inset(1.0), 2.0, EDGE);
}

/// The letters of a unit, one above the other, the middle of the first of them at `at`.
fn stacked(canvas: &mut Canvas<'_>, at: Point, style: Text, apart: f32, unit: [&str; 2]) {
    for (letter, down) in unit.into_iter().zip([0.0, apart]) {
        canvas.text(pt(at.x, at.y + down), style, letter);
    }
}

/// The figures of a wheel that has none where a number does not reach.
fn turning(wheel: [(Option<u8>, f64); 2]) -> impl Iterator<Item = (String, f64)> {
    let figures = wheel.into_iter();
    figures.filter_map(|(figure, above)| Some((figure?.to_string(), above)))
}

/// Lets the figures at both ends of a window sink into its `ground`.
fn fade(canvas: &mut Canvas<'_>, window: Rect, ground: Rgba8) {
    const HIGH: f32 = 14.0;
    let clear = Theme::with_alpha(ground, 0);
    let (top, rest) = window.split_top(HIGH);
    let (_, foot) = rest.split_bottom(HIGH);
    canvas.shade(top, ground, clear);
    canvas.shade(foot, clear, ground);
}

/// The black pointer of a tape, by the corners of its upper half from the tip on: how far right they
/// are, and how far above the middle.
fn outlined(canvas: &mut Canvas<'_>, upper: &[[f32; 2]], ground: Rgba8) {
    let above = upper.iter().map(|[x, up]| pt(*x, CENTRE.y - up));
    let below = upper.iter().rev().map(|[x, up]| pt(*x, CENTRE.y + up));
    let corners: Vec<Point> = above.chain(below).collect();
    canvas.edged_polygon(&corners, ground, 2.0, EDGE);
}
