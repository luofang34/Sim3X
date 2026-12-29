//! The mode controller on the screen.

use core::iter;

use sim_glass::{Rect, Rgba8, Ui, pt};

use sim3x_avionics::command::Command;
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral, Vertical};

use super::super::View;
use super::super::act::Act;
use super::super::forms::Tile;

/// Size of the window, pixels.
pub(super) const SIZE: [f32; 2] = [514.0, 637.0];
/// Side of a button.
const SIDE: f32 = 80.0;
/// What the buttons of a row have between them and at its ends together, with the row itself.
const SPREAD: f32 = 501.0;
/// How far beneath the top of the window the rows of buttons are, and the lines between them.
const ROWS: [f32; 4] = [74.5, 232.5, 390.5, 509.5];
const RULES: [f32; 2] = [194.0, 352.0];
/// Half the length of such a line, and its colour.
const RULE: f32 = 214.0;
const RULED: Rgba8 = Rgba8::rgb(171, 171, 171);
/// Buttons in a full row of modes; the last row stands under the first of them.
const MODES: usize = 4;

/// Draws it.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let title = "Automatic Flight Control System";
    ui.window(window, title, Some(Act::Nothing));
    let shown = view.suite.afcs.shown();
    let director = shown.director;
    let lateral = |modes: &[Lateral]| {
        director.is_some_and(|director| {
            let mut on = iter::once(director.lateral).chain(director.lateral_armed);
            on.any(|mode| modes.contains(&mode))
        })
    };
    let vertical = |modes: &[Vertical]| {
        director.is_some_and(|director| {
            let mut on = iter::once(director.vertical).chain(director.vertical_armed.modes());
            on.any(|mode| modes.contains(&mode))
        })
    };
    // A button that would do nothing is dim.
    let tile = |label: &str, key, lit| {
        Tile::new(label, Act::Send(Command::Afcs(key)))
            .lamp(lit)
            .enabled(view.suite.would_take(key))
    };
    let path = vertical(&[Vertical::Glidepath, Vertical::Glideslope]);
    let course = lateral(&[
        Lateral::Gps,
        Lateral::Vor,
        Lateral::Localizer,
        Lateral::BackCourse,
    ]);
    let mut system = vec![
        tile("AP", AfcsKey::Autopilot, shown.is_engaged),
        tile("FD", AfcsKey::Director, director.is_some()),
    ];
    if view.suite.aircraft.autopilot.fitted.yaw_damper {
        system.push(tile("YD", AfcsKey::YawDamper, shown.is_yaw_damped));
    }
    let protects = shown.protection.is_on;
    system.push(tile("ESP", AfcsKey::Protection(!protects), protects));
    let level = lateral(&[Lateral::Level]);
    system.push(tile("LVL", AfcsKey::Level, level));
    let (up, down) = match director.map(|director| director.vertical) {
        Some(Vertical::Altitude) => ("Higher\nAlt", "Lower\nAlt"),
        Some(Vertical::Airspeed | Vertical::Glide) => ("Slower", "Faster"),
        _ => ("Nose\nUp", "Nose\nDown"),
    };
    let wheel = |label: &str, clicks| {
        let key = AfcsKey::Wheel(clicks);
        let moves = director.is_some() && view.suite.would_take(key);
        Tile::new(label, Act::Send(Command::Afcs(key))).enabled(moves)
    };
    let rows = [
        system,
        vec![
            tile("HDG", AfcsKey::Heading, lateral(&[Lateral::Heading])),
            tile("TRK", AfcsKey::Track, lateral(&[Lateral::Track])),
            tile("NAV", AfcsKey::Navigation, course && !path),
            tile("APPR", AfcsKey::Approach, path),
        ],
        vec![
            tile(
                "IAS",
                AfcsKey::Airspeed,
                vertical(&[Vertical::Airspeed, Vertical::Glide]),
            ),
            tile("ALT", AfcsKey::Altitude, vertical(&[Vertical::Altitude])),
            tile(
                "VS",
                AfcsKey::VerticalSpeed,
                vertical(&[Vertical::VerticalSpeed]),
            ),
            tile("VNAV", AfcsKey::Descent, vertical(&[Vertical::Descent])),
        ],
        vec![wheel(up, 1), wheel(down, -1)],
    ];
    lay_out(ui, window, rows);
}

/// Spreads each row evenly over the window.
fn lay_out(ui: &mut Ui<'_, '_, Act>, window: Rect, rows: [Vec<Tile>; 4]) {
    let middle = window.centre().x;
    for (row, down) in rows.into_iter().zip(ROWS) {
        let places = row.len().max(MODES) as f32;
        let gap = (SPREAD - places * SIDE) / (places + 1.0);
        let left = middle - SPREAD / 2.0 + gap;
        for (place, tile) in row.into_iter().enumerate() {
            let x = left + place as f32 * (SIDE + gap);
            tile.draw(ui, Rect::new(x, window.y + down, SIDE, SIDE));
        }
    }
    for down in RULES {
        let y = window.y + down;
        let ends = [pt(middle - RULE, y), pt(middle + RULE, y)];
        ui.canvas.path(&ends, 1.0, RULED);
    }
}
