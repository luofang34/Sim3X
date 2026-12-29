//! The screen of the transponder, white on black, after the figure of its front in
//! 190-01499-00 Rev. H, sec. 2.1: the mode and the code at the left, a page at the right.
//!
//! The places are those of the figure, scaled to the width of the screen. The figures of the code
//! are a little lower and wider there, since the letters of the display are.

mod page;

use sim_glass::{Canvas, FaceId, Point, Rect, Text, Theme, pt};
use sim3x_lines::{Code, TransponderMode};
use sim3x_transponder::{Figures, Page, Screen};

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
/// The word of the identification pulse, at the upper left.
const IDENT: (Point, f32) = (pt(4.0, 26.0), 16.0);
/// The sign of an answer. The guide shows it alone and not on the screen, so its place is assumed.
const REPLY: (Point, f32) = (pt(60.0, 107.0), 18.0);
/// The sign that there are messages, at the lower left (sec. 7.2).
const MESSAGE: (Point, f32) = (pt(4.0, 107.0), 16.0);
/// The words beneath the code.
const BENEATH: (Point, f32) = (pt(188.0, 106.0), 16.0);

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
    if let Page::FlightIdEntry(places) = screen.page {
        page::entry(canvas, places);
        return;
    }
    let (at, size) = MODE;
    canvas.text(at, thin(size).left(), mode(screen.mode));
    let help = match screen.figures {
        Figures::InUse(code) => {
            figures(canvas, code.digits().map(Some));
            help(code)
        }
        Figures::Entry(places) => {
            figures(canvas, places);
            None
        }
    };
    // Figure 7-1. That a code which calls for help goes before it is assumed.
    let silent = screen.is_silent.then_some("NO 1090ES TX");
    if let Some(words) = help.or(silent) {
        let (at, size) = BENEATH;
        canvas.text(at, thin(size), words);
    }
    if screen.is_identifying {
        let (at, size) = IDENT;
        canvas.text(at, thin(size).left(), "IDENT");
    }
    if screen.has_replied {
        let (at, size) = REPLY;
        canvas.text(at, heavy(size).left(), "R");
    }
    if screen.has_message {
        let (at, size) = MESSAGE;
        canvas.text(at, thin(size).left(), "MSG");
    }
    page::draw(canvas, &screen.page, screen.place);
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
