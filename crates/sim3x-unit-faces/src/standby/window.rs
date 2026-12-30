//! What is open over the foot of the page: the menu, the messages, what is selected and the light
//! (sec. 1.4.2, 1.5.2, 1.6, 2.1.3 and 2.1.5). No figure shows what sets the light or selects an
//! altitude: they are like the window for the heading.

use sim_glass::{Canvas, Point, Rect, Rgba8, Theme, pt};
use sim3x_standby::{LightLevel, MenuItem, Message, Page, View, Window};

use crate::faces::bold;

use super::{EDGE, SCREEN, stacked};

/// The foot of every window.
const FOOT: f32 = SCREEN[1] as f32;
/// The edges of windows and boxes, and how round their corners are.
const LINE: f32 = 4.0;
const ROUND: f32 = 5.0;
/// The menu and its inner box area.
const MENU: Rect = Rect::new(2.0, 356.0, 636.0, 120.0);
const BOX_LEFT: f32 = 14.0;
const BOX_TOP: f32 = 368.0;
const BOX_H: f32 = 94.0;
const BOX_GAP: f32 = 10.0;
const BOX_SPAN: f32 = 612.0;
/// Where in a box its name stands and what it holds.
const NAME: f32 = 20.0;
const VALUE: f32 = 62.0;
/// The list of messages: how high its name is, and each line.
const LIST: Rect = Rect::new(2.0, 0.0, 636.0, 0.0);
const TITLE: f32 = 44.0;
const LISTED: f32 = 40.0;
/// How high the window is in which a value is selected, and how wide: more for the long name.
const SELECTING: [f32; 3] = [140.0, 250.0, 314.0];
/// The light at the top of a box and of a window.
const LIGHT: Rgba8 = Rgba8::rgb(66, 68, 72);
/// The light blue of the signs in the menu.
const SIGN: Rgba8 = Rgba8::rgb(93, 180, 222);
/// The sign on the page that there are messages.
const MESSAGES: Rect = Rect::new(174.0, 412.0, 38.0, 38.0);

/// What is open.
pub(super) fn draw(canvas: &mut Canvas<'_>, view: &View) {
    let without_heading = view.heading.is_none();
    match view.window {
        None => {}
        Some(Window::Menu(at)) => menu(canvas, view, at),
        Some(Window::Messages) => messages(canvas, view),
        Some(Window::Heading) => {
            let (title, wide) = if without_heading {
                ("Select Ground Track", SELECTING[2])
            } else {
                ("Select Heading", SELECTING[1])
            };
            let at = selecting(canvas, title, wide);
            degrees(canvas, at, 36.0, view.heading_bug);
        }
        Some(Window::Altitude) => {
            let at = selecting(canvas, "Select Altitude", SELECTING[1]);
            feet(canvas, at, 36.0, view);
        }
        Some(Window::Light) => {
            let at = selecting(canvas, "Backlight", SELECTING[1]);
            let says = match view.light {
                LightLevel::Auto => "Auto".to_owned(),
                LightLevel::ByHand(percent) => format!("{percent}%"),
            };
            canvas.text(at, bold(36.0, Theme::CYAN), &says);
        }
    }
}

/// The sign that there are messages (fig. 1-17).
pub(super) fn message_sign(canvas: &mut Canvas<'_>) {
    canvas.rounded(MESSAGES, 6.0, Some(Theme::WHITE), Some((3.0, Theme::BLACK)));
    exclamation(canvas, MESSAGES.centre(), Theme::BLACK);
}

fn exclamation(canvas: &mut Canvas<'_>, at: Point, colour: Rgba8) {
    canvas.fill(Rect::centred(pt(at.x, at.y - 4.0), 6.0, 15.0), colour);
    canvas.fill(Rect::centred(pt(at.x, at.y + 10.0), 6.0, 6.0), colour);
}

/// A dark field with light from above.
fn field(canvas: &mut Canvas<'_>, over: Rect, edge: Rgba8) {
    canvas.rounded(over, ROUND, Some(Theme::BLACK), None);
    let (light, _) = over.inset(LINE / 2.0).split_top(40.0);
    canvas.gloss(light, LIGHT, Theme::BLACK);
    canvas.rounded(over, ROUND, None, Some((LINE, edge)));
}

/// Figs. 1-15, 1-16 and 1-18.
fn menu(canvas: &mut Canvas<'_>, view: &View, at: MenuItem) {
    canvas.rounded(MENU, ROUND, Some(Theme::BLACK), Some((LINE, EDGE)));
    let has_message = view.messages.iter().any(Option::is_some);
    let items: Vec<MenuItem> = MenuItem::of(has_message, view.hsi_enabled).collect();
    let count = items.len().max(1) as f32;
    let width = (BOX_SPAN - BOX_GAP * (count - 1.0)) / count;
    let value_size = if items.len() >= 5 { 21.0 } else { 24.0 };
    let mut over = Rect::new(BOX_LEFT, BOX_TOP, width, BOX_H);
    for item in items {
        let edge = if item == at { Theme::CYAN } else { EDGE };
        field(canvas, over, edge);
        let middle = over.centre().x;
        let name = match item {
            MenuItem::Back => "Back",
            MenuItem::Message => "Message",
            MenuItem::Heading if view.heading.is_none() => "Track",
            MenuItem::Heading => "Heading",
            MenuItem::Altitude => "Altitude",
            MenuItem::Page if view.page == Page::Pfd => "HSI",
            MenuItem::Page => "PFD",
        };
        canvas.text(pt(middle, over.y + NAME), bold(20.0, Theme::WHITE), name);
        let value = pt(middle, over.y + VALUE);
        match item {
            MenuItem::Back => back(canvas, value),
            MenuItem::Message => {
                let sign = Rect::centred(value, 40.0, 42.0);
                canvas.rounded(sign, 6.0, Some(SIGN), None);
                exclamation(canvas, value, Theme::WHITE);
            }
            MenuItem::Heading => degrees(canvas, value, value_size, view.heading_bug),
            MenuItem::Altitude => feet(canvas, value, value_size, view),
            MenuItem::Page => page_icon(canvas, value, view.page),
        }
        over.x += width + BOX_GAP;
    }
}

/// Miniature compass rose for `HSI` or horizon box for `PFD` (figs. 1-15 and 1-16).
fn page_icon(canvas: &mut Canvas<'_>, at: Point, shown: Page) {
    match shown {
        Page::Pfd => {
            canvas.ring(at, 18.0, 2.0, Theme::WHITE);
            canvas.ring(at, 5.0, 2.0, Theme::MAGENTA);
            canvas.line(
                pt(at.x, at.y - 18.0),
                pt(at.x, at.y + 18.0),
                1.5,
                Theme::WHITE,
            );
        }
        Page::Hsi => {
            let icon = Rect::centred(at, 44.0, 34.0);
            let (sky, ground) = icon.split_top(17.0);
            canvas.fill(sky, Rgba8::rgb(46, 99, 204));
            canvas.fill(ground, Rgba8::rgb(138, 92, 24));
            canvas.line(pt(icon.x, at.y), pt(icon.right(), at.y), 1.5, Theme::WHITE);
            canvas.frame(icon, 1.5, Theme::WHITE);
        }
    }
}

/// The arrow that leads back.
fn back(canvas: &mut Canvas<'_>, at: Point) {
    let quarter = std::f32::consts::FRAC_PI_2;
    let centre = pt(at.x + 4.0, at.y + 4.0);
    // From straight up clockwise to the foot.
    canvas.arc(centre, 13.0, [0.0, 2.2 * quarter], 7.0, SIGN);
    let y = centre.y - 13.0;
    canvas.fill(Rect::new(at.x - 16.0, y - 3.5, 20.5, 7.0), SIGN);
    let tip = [
        pt(at.x - 32.0, y),
        pt(at.x - 15.0, y - 13.0),
        pt(at.x - 15.0, y + 13.0),
    ];
    canvas.polygon(&tip, SIGN);
}

/// Fig. 1-19: the list with a line for each message.
fn messages(canvas: &mut Canvas<'_>, view: &View) {
    let lines = view.messages.iter().flatten().count() as f32;
    let high = TITLE + lines * LISTED + 16.0;
    let over = Rect {
        y: FOOT - 2.0 - high,
        h: high,
        ..LIST
    };
    field(canvas, over, EDGE);
    let title = pt(over.centre().x, over.y + TITLE / 2.0 + 2.0);
    canvas.text(title, bold(20.0, Theme::WHITE), "Message");
    let list = Rect::new(
        over.x + 10.0,
        over.y + TITLE,
        over.w - 20.0,
        high - TITLE - 10.0,
    );
    canvas.fill(list, Theme::BLACK);
    canvas.frame(list, 1.5, EDGE);
    let mut y = list.y + 3.0 + LISTED / 2.0;
    for message in view.messages.iter().flatten() {
        let says = match message {
            Message::ExternalPowerLost => "External Power Lost",
            Message::LowBattery => "Low battery",
            Message::NoNavigator => "Not receiving RS-232 data",
        };
        let style = bold(20.0, Theme::WHITE).left();
        canvas.text(pt(list.x + 14.0, y), style, says);
        y += LISTED;
    }
}

/// Fig. 2-30: the window in which a value is selected. Its place is given back.
fn selecting(canvas: &mut Canvas<'_>, title: &str, wide: f32) -> Point {
    let [high, ..] = SELECTING;
    let middle = SCREEN[0] as f32 / 2.0;
    let over = Rect::new(middle - wide / 2.0, FOOT - high, wide, high - 2.0);
    field(canvas, over, EDGE);
    let title_at = pt(middle, over.y + 23.0);
    canvas.text(title_at, bold(20.0, Theme::WHITE), title);
    pt(middle, over.y + 85.0)
}

/// A direction, or dashes until one is selected.
pub(super) fn degrees(canvas: &mut Canvas<'_>, at: Point, size: f32, deg: Option<u16>) {
    let style = bold(size, Theme::CYAN);
    let says = deg.map_or_else(|| "---".to_owned(), |deg| format!("{deg:03}"));
    canvas.text(at, style, &says);
    let end = at.x + canvas.width(style, "000") / 2.0;
    let radius = size * 0.13;
    let sign = pt(end + radius + 2.0, at.y - size * 0.3);
    canvas.ring(sign, radius, size * 0.09, Theme::CYAN);
}

/// The selected altitude, or dashes until there is one.
fn feet(canvas: &mut Canvas<'_>, at: Point, size: f32, view: &View) {
    let style = bold(size, Theme::CYAN);
    let bug = view.altitude_bug;
    let says = bug.map_or_else(|| "-----".to_owned(), |bug| bug.feet.to_string());
    canvas.text(at, style, &says);
    let end = at.x + canvas.width(style, &says) / 2.0;
    let unit = bold(size * 0.4, Theme::CYAN);
    let first = pt(end + size * 0.22, at.y - size * 0.24);
    stacked(canvas, first, unit, size * 0.48, ["f", "t"]);
}
