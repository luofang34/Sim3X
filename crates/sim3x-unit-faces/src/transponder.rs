//! The screen of the transponder, white on black, after the figure of its front in
//! 190-01499-00 Rev. H, sec. 2.1: the mode and the code at the left, the page at the right.
//!
//! The places are those of the figure, scaled to the width of the screen. The figures of the code
//! are a little lower and wider there, since the letters of the display are.

use sim_glass::{Canvas, FaceId, Point, Rect, Text, Theme, pt};
use sim3x_lines::{Code, TransponderMode};
use sim3x_transponder::{Figures, Screen};

use crate::faces::whole;

/// Its size, pixels.
pub const SCREEN: [u32; 2] = [600, 124];

/// The mode: where its letters begin and how high they are.
const MODE: (Point, f32) = (pt(4.0, 63.0), 25.0);
/// The code: the middle of its first figure, how high it is and how far the next one stands.
const CODE: (Point, f32) = (pt(104.0, 50.0), 64.0);
const FIGURE: f32 = 56.0;
/// The line under a place that is not filled yet.
const BLANK: [f32; 2] = [36.0, 5.0];
/// The page: the middle of its name and of what it shows, and their heights.
const PAGE: [(Point, f32); 2] = [(pt(442.0, 36.0), 20.0), (pt(442.0, 77.0), 32.0)];
/// The bar at the right, with an arrow at each end.
const BAR: Rect = Rect::new(584.0, 26.0, 8.0, 74.0);
const ARROW: f32 = 9.0;
/// The word of the identification pulse, at the upper left.
const IDENT: (Point, f32) = (pt(4.0, 26.0), 16.0);
/// The sign of an answer. The guide shows it alone and not on the screen, so its place is assumed.
const REPLY: (Point, f32) = (pt(4.0, 101.0), 18.0);
/// The word beneath a code that calls for help.
const HELP: (Point, f32) = (pt(188.0, 106.0), 16.0);

/// Thin letters.
const fn thin(size: f32) -> Text {
    Text::new(FaceId::Flight, size, Theme::WHITE)
}

/// Heavy ones.
const fn heavy(size: f32) -> Text {
    Text::new(FaceId::FlightBold, size, Theme::WHITE)
}

/// Draws the screen of a unit that is on.
pub(crate) fn draw(canvas: &mut Canvas<'_>, screen: &Screen) {
    canvas.fill(whole(SCREEN), Theme::BLACK);
    let (at, size) = MODE;
    canvas.text(at, thin(size).left(), mode(screen.mode));
    match screen.figures {
        Figures::InUse(code) => {
            figures(canvas, code.digits().map(Some));
            if let Some(word) = help(code) {
                let (at, size) = HELP;
                canvas.text(at, thin(size), word);
            }
        }
        Figures::Entry(places) => figures(canvas, places),
    }
    if screen.is_identifying {
        let (at, size) = IDENT;
        canvas.text(at, thin(size).left(), "IDENT");
    }
    if screen.has_replied {
        let (at, size) = REPLY;
        canvas.text(at, heavy(size).left(), "R");
    }
    page(canvas, screen.flight_id.as_str());
}

/// The modes as the keys and the screen name them (sec. 2.1).
const fn mode(mode: TransponderMode) -> &'static str {
    match mode {
        TransponderMode::Standby => "SBY",
        TransponderMode::On => "ON",
        TransponderMode::Altitude => "ALT",
    }
}

/// What the screen says of a code for lost communication or for an emergency (sec. 2.3).
fn help(code: Code) -> Option<&'static str> {
    match code.digits() {
        [7, 6, 0, 0] => Some("LOST COMM"),
        [7, 7, 0, 0] => Some("EMERGENCY"),
        _ => None,
    }
}

fn figures(canvas: &mut Canvas<'_>, places: [Option<u8>; 4]) {
    let (first, size) = CODE;
    for (nth, digit) in places.into_iter().enumerate() {
        let at = pt(first.x + FIGURE * nth as f32, first.y);
        match digit {
            Some(digit) => canvas.text(at, heavy(size), &digit.to_string()),
            None => {
                let foot = pt(at.x, at.y + size / 2.0);
                canvas.fill(Rect::centred(foot, BLANK[0], BLANK[1]), Theme::WHITE);
            }
        }
    }
}

/// The page with the flight identification, the only one the unit has.
fn page(canvas: &mut Canvas<'_>, flight_id: &str) {
    let [(name_at, name), (value_at, value)] = PAGE;
    canvas.text(name_at, thin(name), "FLIGHT ID");
    canvas.text_fitted(value_at, heavy(value), 240.0, flight_id);
    let middle = BAR.centre().x;
    canvas.fill(BAR, Theme::WHITE);
    for (foot, tip) in [(BAR.y - 2.0, -ARROW), (BAR.bottom() + 2.0, ARROW)] {
        let arrow = [
            pt(middle - 7.0, foot),
            pt(middle, foot + tip),
            pt(middle + 7.0, foot),
        ];
        canvas.polygon(&arrow, Theme::WHITE);
    }
}
