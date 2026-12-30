//! The G5 HSI page (190-01112-12 Rev. M, sec. 1.4.1.2, 2.2, 2.2.1.1, 2.2.2 and 2.3.1; figs. 1-8,
//! 1-10, 1-14, 2-33 to 2-35 and 2-40).

use glass_instruments::whole_degrees;
use sim_glass::{Canvas, Point, Rect, Rgba8, Theme, pt};
use sim3x_standby::View;

use crate::faces::bold;

use super::{CENTRE, EDGE, failed, hsi_nav};

/// Outer radius of the rotating compass ticks, pixels.
pub(super) const CARD_R: f32 = 186.0;
/// Inner end of 10-degree major ticks and 5-degree minor ticks.
const MAJOR_LEN: f32 = 18.0;
const MINOR_LEN: f32 = 10.0;
/// Radius at which cardinal letters and 30-degree labels sit upright.
const LABEL_R: f32 = 146.0;
/// Current heading/track readout box centered above the card.
const BOX: Rect = Rect::new(268.0, 6.0, 104.0, 36.0);
/// Wider top box when showing `TRK <deg>°` on heading failure (fig. 1-8).
const TRK_BOX: Rect = Rect::new(250.0, 6.0, 140.0, 36.0);
/// Small red-X `HDG` badge shown beside `TRK` on heading failure (fig. 1-8).
const HDG_FAIL: Rect = Rect::new(398.0, 10.0, 64.0, 28.0);
/// Selected heading/track box at lower right (figs. 1-14 and 2-33).
const SELECTED: Rect = Rect::new(488.0, 434.0, 138.0, 38.0);
/// Dimmed tick colour when both heading and ground track are unavailable (fig. 1-10).
const DIM_TICK: Rgba8 = Rgba8::rgb(120, 120, 120);

/// Draws the HSI page.
pub(super) fn draw(canvas: &mut Canvas<'_>, view: &View) {
    let track = view.ground.map(|ground| ground.track_deg);
    let (deg, is_track) = match (view.heading, track) {
        (Some(heading), _) => (Some(heading.deg), false),
        (None, Some(track)) => (Some(track), true),
        (None, None) => (None, false),
    };
    let top_deg = deg.unwrap_or(0.0);
    compass_ticks(canvas, top_deg, deg.is_some());
    if let Some(deg) = deg {
        let bug_colour = if is_track {
            Theme::MAGENTA
        } else {
            Theme::CYAN
        };
        if let Some(nav) = &view.nav {
            hsi_nav::bearing_pointers(canvas, nav, deg);
            hsi_nav::cdi(canvas, nav, deg);
        }
        compass_labels(canvas, deg);
        if let Some(track_deg) = track {
            track_marker(canvas, rel_deg(track_deg, deg));
        }
        if let Some(bug_deg) = view.heading_bug {
            bug_sign(canvas, rel_deg(f64::from(bug_deg), deg), bug_colour);
        }
        aircraft(canvas);
        lubber(canvas);
        readout(canvas, view, deg, is_track);
        if let Some(wind) = view.wind {
            hsi_nav::wind_box(canvas, wind, deg, view.battery.is_some());
        }
        if let Some(nav) = &view.nav {
            hsi_nav::corner_boxes(canvas, nav);
        }
        selected_box(canvas, view.heading_bug, bug_colour);
    } else {
        aircraft(canvas);
        lubber(canvas);
        failed::word(canvas, BOX, BOX.centre(), 20.0, "HDG");
    }
}

/// Angle clockwise from the top of the card, degrees.
pub(super) fn rel_deg(target: f64, heading: f64) -> f32 {
    ((target - heading + 180.0).rem_euclid(360.0) - 180.0) as f32
}

/// Unit point on the card at `angle_deg` clockwise from straight up.
fn polar(radius: f32, angle_deg: f32) -> Point {
    let rad = angle_deg.to_radians();
    pt(CENTRE.x + radius * rad.sin(), CENTRE.y - radius * rad.cos())
}

/// Rotating compass card ticks.
fn compass_ticks(canvas: &mut Canvas<'_>, heading_deg: f64, has_labels: bool) {
    let tick_colour = if has_labels { Theme::WHITE } else { DIM_TICK };
    let mut step = 0_u16;
    while step < 360 {
        let angle = rel_deg(f64::from(step), heading_deg);
        let major = step.is_multiple_of(10);
        let len = if major { MAJOR_LEN } else { MINOR_LEN };
        let width = if major { 2.5 } else { 1.5 };
        canvas.line(
            polar(CARD_R - len, angle),
            polar(CARD_R, angle),
            width,
            tick_colour,
        );
        step = step.wrapping_add(5);
    }
}

/// Upright cardinal letters and 30-degree labels drawn above rotating pointers for legibility.
fn compass_labels(canvas: &mut Canvas<'_>, heading_deg: f64) {
    let mut step = 0_u16;
    while step < 360 {
        let angle = rel_deg(f64::from(step), heading_deg);
        canvas.text(
            polar(LABEL_R, angle),
            bold(22.0, Theme::WHITE),
            card_label(step),
        );
        step = step.wrapping_add(30);
    }
}

/// Cardinal letter or tens-of-degrees label matching figs. 1-14 and 2-33.
fn card_label(deg: u16) -> &'static str {
    match deg {
        0 => "N",
        30 => "3",
        60 => "6",
        90 => "E",
        120 => "12",
        150 => "15",
        180 => "S",
        210 => "21",
        240 => "24",
        270 => "W",
        300 => "30",
        330 => "33",
        _ => "",
    }
}

/// Magenta dashed radial line and triangle marking current ground track.
fn track_marker(canvas: &mut Canvas<'_>, angle_deg: f32) {
    let mut r = 28.0_f32;
    let end = CARD_R - 22.0;
    while r < end {
        let next = (r + 12.0).min(end);
        canvas.line(
            polar(r, angle_deg),
            polar(next, angle_deg),
            2.0,
            Theme::MAGENTA,
        );
        r += 22.0;
    }
    let tip = polar(CARD_R - 14.0, angle_deg);
    let base_l = polar(CARD_R - 2.0, angle_deg - 2.8);
    let base_r = polar(CARD_R - 2.0, angle_deg + 2.8);
    canvas.polygon(&[tip, base_l, base_r], Theme::MAGENTA);
}

/// Notched heading/track bug on the compass card rim.
fn bug_sign(canvas: &mut Canvas<'_>, angle_deg: f32, colour: Rgba8) {
    let rad = angle_deg.to_radians();
    let at = polar(CARD_R, angle_deg);
    canvas.placed(at, rad, |canvas| {
        let corners = [
            pt(-16.0, -8.0),
            pt(-8.0, -8.0),
            pt(0.0, 2.0),
            pt(8.0, -8.0),
            pt(16.0, -8.0),
            pt(16.0, 8.0),
            pt(-16.0, 8.0),
        ];
        canvas.edged_polygon(&corners, colour, 1.5, Theme::BLACK);
    });
}

/// White miniature aircraft silhouette at the centre of the compass card.
fn aircraft(canvas: &mut Canvas<'_>) {
    let body = [
        pt(CENTRE.x, CENTRE.y - 24.0),
        pt(CENTRE.x + 4.0, CENTRE.y - 16.0),
        pt(CENTRE.x + 4.0, CENTRE.y - 6.0),
        pt(CENTRE.x + 24.0, CENTRE.y + 4.0),
        pt(CENTRE.x + 24.0, CENTRE.y + 10.0),
        pt(CENTRE.x + 4.0, CENTRE.y + 6.0),
        pt(CENTRE.x + 4.0, CENTRE.y + 18.0),
        pt(CENTRE.x + 12.0, CENTRE.y + 24.0),
        pt(CENTRE.x + 12.0, CENTRE.y + 28.0),
        pt(CENTRE.x, CENTRE.y + 25.0),
        pt(CENTRE.x - 12.0, CENTRE.y + 28.0),
        pt(CENTRE.x - 12.0, CENTRE.y + 24.0),
        pt(CENTRE.x - 4.0, CENTRE.y + 18.0),
        pt(CENTRE.x - 4.0, CENTRE.y + 6.0),
        pt(CENTRE.x - 24.0, CENTRE.y + 10.0),
        pt(CENTRE.x - 24.0, CENTRE.y + 4.0),
        pt(CENTRE.x - 4.0, CENTRE.y - 6.0),
        pt(CENTRE.x - 4.0, CENTRE.y - 16.0),
    ];
    canvas.edged_polygon(&body, Theme::WHITE, 1.5, Theme::BLACK);
}

/// White triangular lubber pointer directly below the readout box.
fn lubber(canvas: &mut Canvas<'_>) {
    let tip = [
        pt(CENTRE.x - 10.0, BOX.bottom() - 1.0),
        pt(CENTRE.x, BOX.bottom() + 13.0),
        pt(CENTRE.x + 10.0, BOX.bottom() - 1.0),
    ];
    canvas.polygon(&tip, Theme::WHITE);
}

/// Top centre heading or track readout box.
fn readout(canvas: &mut Canvas<'_>, view: &View, deg: f64, is_track: bool) {
    let colour = if is_track {
        Theme::MAGENTA
    } else if view.heading.is_some_and(|heading| heading.is_doubtful) {
        Theme::YELLOW
    } else {
        Theme::WHITE
    };
    let shown = whole_degrees(deg as f32).map_or_else(|| "---".to_owned(), |d| format!("{d:03}"));
    if is_track {
        canvas.fill(TRK_BOX, Theme::BLACK);
        canvas.frame(TRK_BOX, 2.0, EDGE);
        let style = bold(22.0, colour);
        canvas.text(
            pt(TRK_BOX.x + 28.0, TRK_BOX.centre().y),
            bold(14.0, Theme::WHITE),
            "TRK",
        );
        let text = format!("{shown}\u{b0}");
        canvas.text(pt(TRK_BOX.x + 94.0, TRK_BOX.centre().y), style, &text);
        failed::word(canvas, HDG_FAIL, HDG_FAIL.centre(), 16.0, "HDG");
    } else {
        canvas.fill(BOX, Theme::BLACK);
        canvas.frame(BOX, 2.0, EDGE);
        let text = format!("{shown}\u{b0}");
        canvas.text(BOX.centre(), bold(24.0, colour), &text);
    }
}

/// Lower-right selected heading/track box with notched bug icon (figs. 1-14 and 2-33).
fn selected_box(canvas: &mut Canvas<'_>, deg: Option<u16>, colour: Rgba8) {
    canvas.rounded(SELECTED, 4.0, Some(Theme::BLACK), Some((2.0, EDGE)));
    let y = SELECTED.centre().y;
    canvas.placed(pt(SELECTED.x + 22.0, y), 0.0, |canvas| {
        let icon = [
            pt(-10.0, -9.0),
            pt(10.0, -9.0),
            pt(10.0, -3.5),
            pt(2.0, 0.0),
            pt(10.0, 3.5),
            pt(10.0, 9.0),
            pt(-10.0, 9.0),
        ];
        canvas.polygon(&icon, colour);
    });
    let text = deg.map_or_else(|| "---\u{b0}".to_owned(), |d| format!("{d:03}\u{b0}"));
    canvas.text(pt(SELECTED.x + 86.0, y), bold(22.0, colour), &text);
}
