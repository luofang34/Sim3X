//! The strip of the heading (sec. 2.1.5).

use glass_instruments::whole_degrees;
use sim_glass::{Canvas, Rect, Rgba8, Theme, pt};
use sim3x_standby::View;

use crate::faces::bold;

use super::{CENTRE, DULL, EDGE, HEADING, failed, marks, window};

/// Pixels that a degree takes.
const PX_PER_DEG: f32 = 10.0;
/// Behind the figures, and at the ends of the strip.
const GROUND: Rgba8 = Rgba8::rgb(43, 68, 156);
const END: Rgba8 = Rgba8::rgb(26, 34, 92);
const ENDS: f32 = 16.0;
/// The box round the heading, and where its tip points.
const BOX: Rect = Rect::new(286.0, 2.0, 68.0, 31.0);
const TIP: f32 = 41.0;
/// Half the room of the sign of the degrees.
const SIGN: f32 = 4.0;
/// The magenta sign of the track: its height and half its width.
const TRACK: [f32; 2] = [10.0, 10.0];

/// The bug of the selected heading: half its width, its height, and how deep it is cut.
const BUG: [f32; 3] = [17.0, 14.0, 8.0];
/// The box with the selected heading, under the left end of the strip.
const SELECTED: Rect = Rect::new(137.0, 56.0, 136.0, 25.0);

/// The magnetic heading. Without one the strip goes by the track over the ground, as the unit does
/// without a magnetometer, and without that too it is lost.
pub(super) fn draw(canvas: &mut Canvas<'_>, view: &View) {
    let track = view.ground.map(|ground| ground.track_deg);
    let (deg, colour) = match (view.heading, track) {
        (Some(heading), _) if heading.is_doubtful => (heading.deg, Theme::YELLOW),
        (Some(heading), _) => (heading.deg, Theme::WHITE),
        (None, Some(track)) => (track, Theme::WHITE),
        (None, None) => return failed::heading(canvas),
    };
    let off = |of: f64| ((of - deg + 180.0).rem_euclid(360.0) - 180.0) as f32 * PX_PER_DEG;
    let bug = view.heading_bug.map(|bug| off(f64::from(bug)));
    // That of a track is magenta (fig. 2-31).
    let (name, bug_colour) = match view.heading {
        Some(_) => ("HDG", Theme::CYAN),
        None => ("TRK", Theme::MAGENTA),
    };
    canvas.fill(HEADING, GROUND);
    canvas.clipped(HEADING, |canvas| {
        card(canvas, deg as f32);
        if let Some(off) = bug {
            bug_sign(canvas, CENTRE.x + off, bug_colour);
        }
        if let (Some(_), Some(track)) = (view.heading, track) {
            track_sign(canvas, CENTRE.x + off(track));
        }
    });
    let is_beyond = bug.is_some_and(|off| off.abs() > HEADING.w / 2.0);
    if is_beyond || view.heading_is_followed {
        selected(canvas, name, view.heading_bug);
    }
    ends(canvas);
    readout(canvas, deg as f32, colour);
}

/// The marks round `deg` and their figures.
fn card(canvas: &mut Canvas<'_>, deg: f32) {
    // A figure whose mark is outside can reach in.
    let reach = HEADING.w / 2.0 / PX_PER_DEG + 3.0;
    let foot = HEADING.bottom();
    for value in marks(1.0, None)
        .between(deg - reach, deg + reach)
        .into_iter()
        .flatten()
    {
        let x = CENTRE.x + (value - deg) * PX_PER_DEG;
        let high = if value % 5.0 == 0.0 { 11.0 } else { 3.5 };
        canvas.fill(Rect::new(x - 1.75, foot - high, 3.5, high), DULL);
        if value % 10.0 == 0.0 {
            canvas.text(pt(x, 20.0), bold(13.0, DULL), &three(value));
        }
    }
}

/// The shade at the ends of the strip, over its marks. A shaded area goes from its top down, so each
/// is turned with its top to the middle.
fn ends(canvas: &mut Canvas<'_>) {
    let quarter = std::f32::consts::FRAC_PI_2;
    let left = (pt(HEADING.x + ENDS, HEADING.y), quarter);
    let right = (pt(HEADING.right() - ENDS, HEADING.bottom()), -quarter);
    for (corner, turned) in [left, right] {
        canvas.placed(corner, turned, |canvas| {
            let end = Rect::new(0.0, 0.0, HEADING.h, ENDS);
            canvas.shade(end, Theme::with_alpha(END, 0), END);
        });
    }
}

/// A heading as it is written: three figures, and north is 360.
fn three(deg: f32) -> String {
    whole_degrees(deg).map_or_else(|| "---".to_owned(), |deg| format!("{deg:03}"))
}

fn bug_sign(canvas: &mut Canvas<'_>, x: f32, colour: Rgba8) {
    let ([half, high, cut], foot) = (BUG, HEADING.bottom());
    let top = foot - high;
    let corners = [
        pt(x - half, top),
        pt(x - half * 0.55, top),
        pt(x, top + cut),
        pt(x + half * 0.55, top),
        pt(x + half, top),
        pt(x + half, foot),
        pt(x - half, foot),
    ];
    canvas.edged_polygon(&corners, colour, 2.0, Theme::BLACK);
}

/// What is selected, in figures: while the display sets it (190-02472-02 Rev. 10, sec. 8.17), and
/// while it lies beyond the strip, where no bug says it (assumed).
fn selected(canvas: &mut Canvas<'_>, name: &str, deg: Option<u16>) {
    canvas.rounded(SELECTED, 4.0, Some(Theme::BLACK), Some((2.0, EDGE)));
    let y = SELECTED.centre().y;
    let at = pt(SELECTED.x + 9.0, y);
    canvas.text(at, bold(14.0, Theme::WHITE).left(), name);
    window::degrees(canvas, pt(SELECTED.right() - 42.0, y), 17.0, deg);
}

fn track_sign(canvas: &mut Canvas<'_>, x: f32) {
    let ([high, half], foot) = (TRACK, HEADING.bottom());
    let corners = [pt(x, foot - high), pt(x - half, foot), pt(x + half, foot)];
    canvas.edged_polygon(&corners, Theme::MAGENTA, 2.0, Theme::BLACK);
}

fn readout(canvas: &mut Canvas<'_>, deg: f32, colour: Rgba8) {
    let (foot, x) = (BOX.bottom(), CENTRE.x);
    canvas.fill(BOX, Theme::BLACK);
    canvas.frame(BOX, 2.0, EDGE);
    let tip = [pt(x - 7.0, foot - 1.0), pt(x, TIP), pt(x + 7.0, foot - 1.0)];
    canvas.polygon(&tip, Theme::BLACK);
    canvas.path(&tip, 2.0, EDGE);
    // The figures and the sign of the degrees stand in the middle together.
    let style = bold(18.4, colour);
    let at = pt(x - SIGN, BOX.centre().y);
    canvas.text(at, style, &three(deg));
    let end = at.x + canvas.width(style, "000") / 2.0;
    canvas.ring(pt(end + SIGN, at.y - 6.0), 2.6, 1.8, colour);
}
