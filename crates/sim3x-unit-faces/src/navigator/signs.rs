//! What stands for a waypoint and for a direct course on the pages with the flight plan.

use sim_glass::{ButtonLook, Canvas, PageCaps, Point, Rect, Rgba8, Text, Theme, Ui, pt};
use sim3x_navigator::{ApproachFix, PlanTouch, Touch, WaypointKind};

use super::keys::{Key, Look};
use crate::faces::bold;

/// How far the disc reaches on which stands what the point of an approach is for.
pub(super) const FIX_DISC: f32 = 8.0;

/// The colour of the signs for a waypoint of the crew and for a visual reporting point, measured in
/// fig. 7-22 and 12-11.
const ORANGE: Rgba8 = Rgba8::rgb(240, 134, 34);

/// A key that is drawn with what stands on it.
pub(super) fn bare(place: Rect, touch: PlanTouch) -> Key {
    Key::new(place, Look::Bare, Touch::Plan(touch))
}

/// The body of such a key.
pub(super) fn body(canvas: &mut Canvas<'_>, place: Rect) {
    // A finger goes by the table of keys.
    let mut hits = Vec::new();
    Ui::<Touch>::new(canvas, &mut hits, None).button_body(place, ButtonLook::default());
}

/// An identifier and a name in `place`, with the symbol of what it is.
pub(super) fn waypoint(
    canvas: &mut Canvas<'_>,
    place: Rect,
    [ident, name]: [&str; 2],
    kind: Option<WaypointKind>,
    [upper, lower]: [Rgba8; 2],
) {
    let left = place.x + 10.0;
    let large = bold(PageCaps::VALUE, upper).left();
    let at = pt(left, place.y + place.h * 0.32);
    canvas.text_fitted(at, large, place.w - 62.0, ident);
    let small = bold(PageCaps::LABEL, lower).left();
    let below = pt(left, place.y + place.h * 0.74);
    canvas.text_fitted(below, small, place.w - 18.0, name);
    if let Some(kind) = kind {
        symbol(canvas, pt(place.right() - 15.0, at.y), kind);
    }
}

/// What the point of an approach is for, on a disc round `at` (fig. 6-20 and 8-48).
pub(super) fn fix_disc(canvas: &mut Canvas<'_>, at: Point, fix: ApproachFix, colour: Rgba8) {
    canvas.disc(at, FIX_DISC, colour);
    let style = bold(PageCaps::LABEL, Theme::BLACK);
    canvas.text(at, style, fix.letter());
}

/// The room that the [`symbol`] of `kind` takes at `at`.
pub(crate) fn room(at: Point, kind: WaypointKind) -> Rect {
    // How far it reaches to both sides, up and down.
    let [aside, above, below] = match kind {
        WaypointKind::Airport => [8.5; 3],
        WaypointKind::Intersection => [6.1, 7.0, 3.5],
        WaypointKind::Vor => [8.0, 7.1, 7.1],
        WaypointKind::Ndb => [7.3; 3],
        WaypointKind::User => [5.3; 3],
        // Its ring, which ends where the words of the point begin.
        WaypointKind::Visual => [10.95; 3],
    };
    Rect::new(at.x - aside, at.y - above, 2.0 * aside, above + below)
}

/// The symbol of a waypoint, simpler than those of the figures: what kind of airport it is they
/// tell as well, and here nobody does (table 8-19).
pub(super) fn symbol(canvas: &mut Canvas<'_>, at: Point, kind: WaypointKind) {
    const HALF: f32 = 7.0;
    let corners = |count: usize, from_deg: f32| -> Vec<Point> {
        let step = 360.0 / count as f32;
        let corner = |nth: usize| (from_deg + step * nth as f32).to_radians();
        let corners = (0..count).map(|nth| sim_glass::polar(at, HALF, corner(nth)));
        corners.collect()
    };
    match kind {
        WaypointKind::Airport => {
            canvas.disc(at, HALF - 1.0, Theme::FOCUS);
            for way in [[0.0, 1.0], [1.0, 0.0]] {
                let [x, y] = way.map(|share: f32| share * (HALF + 1.5));
                canvas.line(
                    pt(at.x - x, at.y - y),
                    pt(at.x + x, at.y + y),
                    2.0,
                    Theme::FOCUS,
                );
            }
            canvas.line(
                pt(at.x, at.y - 4.0),
                pt(at.x, at.y + 4.0),
                2.0,
                Theme::BLACK,
            );
        }
        WaypointKind::Intersection => canvas.polygon(&corners(3, 0.0), Theme::FOCUS),
        WaypointKind::Vor => {
            canvas.outline(&corners(6, 90.0), 2.0, Theme::FOCUS);
            canvas.disc(at, 1.5, Theme::FOCUS);
        }
        WaypointKind::Ndb => {
            canvas.ring(at, HALF - 1.0, 2.5, Theme::MAGENTA);
            canvas.disc(at, 1.5, Theme::MAGENTA);
        }
        WaypointKind::Visual => {
            canvas.polygon(&corners(3, 0.0), ORANGE);
            reporting_ring(canvas, at);
        }
        WaypointKind::User => canvas.fill(Rect::centred(at, 10.5, 10.5), ORANGE),
    }
}

/// The broken ring round the sign of a visual reporting point, with a dash at its top (fig. 12-11).
fn reporting_ring(canvas: &mut Canvas<'_>, at: Point) {
    const DASHES: u8 = 7;
    const DASH: f32 = 0.41;
    let step = std::f32::consts::TAU / f32::from(DASHES);
    for nth in 0..DASHES {
        let start = step * f32::from(nth) - DASH / 2.0;
        canvas.arc(at, 10.0, [start, DASH], 2.0, ORANGE);
    }
}

/// The sign of a direct course: a letter with an arrow through it.
pub(super) fn direct(canvas: &mut Canvas<'_>, at: Point, colour: Rgba8) {
    canvas.text(at, bold(PageCaps::TITLE, colour), "D");
    canvas.line(pt(at.x - 9.0, at.y), pt(at.x + 11.0, at.y), 1.5, colour);
    head(canvas, pt(at.x + 15.0, at.y), colour);
}

/// The arrow from one point to the next.
pub(super) fn arrow(canvas: &mut Canvas<'_>, centre: Point, colour: Rgba8) {
    let ends = [pt(centre.x - 8.0, centre.y), pt(centre.x + 3.0, centre.y)];
    canvas.path(&ends, 2.0, colour);
    head(canvas, pt(centre.x + 8.0, centre.y), colour);
}

/// Two points with an arrow between them, and what stands behind them, in the middle of `place`.
pub(super) fn from_to(
    canvas: &mut Canvas<'_>,
    place: Rect,
    style: Text,
    names: [&str; 2],
    behind: &str,
) {
    const ARROW: f32 = 28.0;
    const SPACE: f32 = 6.0;
    let style = style.left();
    let tail = if behind.is_empty() {
        0.0
    } else {
        SPACE + canvas.width(style, behind)
    };
    let room = (place.w - ARROW - tail) / 2.0;
    let [first, last] = names.map(|name| canvas.width(style, name).min(room));
    let y = place.centre().y;
    let left = place.centre().x - (first + ARROW + last + tail) / 2.0;
    let [from, to] = names;
    canvas.text_fitted(pt(left, y), style, room, from);
    let left = left + first;
    arrow(canvas, pt(left + ARROW / 2.0, y), style.colour);
    canvas.text_fitted(pt(left + ARROW, y), style, room, to);
    canvas.text(pt(left + ARROW + last + SPACE, y), style, behind);
}

/// The head of an arrow to the right that ends at `tip`.
pub(super) fn head(canvas: &mut Canvas<'_>, tip: Point, colour: Rgba8) {
    let corners = [
        tip,
        pt(tip.x - 7.0, tip.y - 5.0),
        pt(tip.x - 7.0, tip.y + 5.0),
    ];
    canvas.polygon(&corners, colour);
}
