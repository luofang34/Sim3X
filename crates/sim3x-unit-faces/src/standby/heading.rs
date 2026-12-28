//! The strip of the heading (sec. 2.1.5).

use glass_instruments::whole_degrees;
use sim_glass::{Canvas, Rect, Rgba8, Theme, pt};
use sim3x_standby::View;

use crate::faces::bold;

use super::{CENTRE, DULL, EDGE, HEADING, failed, marks};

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
    canvas.fill(HEADING, GROUND);
    canvas.clipped(HEADING, |canvas| {
        card(canvas, deg as f32);
        if let (Some(_), Some(track)) = (view.heading, track) {
            let off = (track - deg + 180.0).rem_euclid(360.0) - 180.0;
            track_sign(canvas, CENTRE.x + off as f32 * PX_PER_DEG);
        }
    });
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
