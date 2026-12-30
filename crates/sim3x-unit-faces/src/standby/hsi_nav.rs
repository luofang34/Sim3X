//! External navigation overlays for the G5 HSI page: wind vector, distance, selected course/DTK,
//! CDI, TO/FROM triangle, nav source/scale labels, and bearing pointers (190-01112-12 Rev. M,
//! sec. 2.2, 2.2.1.1 and 2.3.1; figs. 2-33 to 2-35 and 2-40).

use glass_instruments::whole_degrees;
use sim_glass::{Canvas, Rect, Rgba8, Theme, pt};
use sim3x_standby::{BearingKind, BearingPointer, Nav, NavKind, ToFrom, Wind};

use crate::faces::bold;

use super::hsi::{CARD_R, rel_deg};
use super::{CENTRE, EDGE};

/// Radius of the white ring separating bearing pointers from the CDI (sec. 2.2.1.1).
const BEARING_RING_R: f32 = 108.0;
/// Outer reach of the CDI course arrow inside the compass rose.
const ARROW_TIP_Y: f32 = -(CARD_R - 22.0);
/// Outer reach of the bearing pointer shafts.
const BRG_OUTER_Y: f32 = CARD_R - 22.0;
/// Spacing of the two CDI dots on each side of centre, pixels.
const DOT_STEP: f32 = 32.0;
/// Full-scale lateral deflection of the CDI bar, pixels (aligned with outer dot).
const MAX_DEV_PX: f32 = DOT_STEP * 2.0;
/// Top-right distance readout box (fig. 2-33).
const DIST_BOX: Rect = Rect::new(452.0, 6.0, 174.0, 38.0);
/// Lower-left selected course / desired track readout box (fig. 2-33).
const COURSE_BOX: Rect = Rect::new(14.0, 434.0, 152.0, 38.0);
/// Bearing pointer source boxes on lower left and lower right (figs. 2-33 and 2-40).
const BRG1_BOX: Rect = Rect::new(14.0, 380.0, 86.0, 48.0);
const BRG2_BOX: Rect = Rect::new(540.0, 380.0, 86.0, 48.0);

/// Colour for the selected navigation source (sec. 2.3.1).
const fn nav_colour(kind: NavKind) -> Rgba8 {
    match kind {
        NavKind::Gps => Theme::MAGENTA,
        NavKind::Vor | NavKind::Loc => Theme::GREEN,
    }
}

/// Short label for the active navigation source (table 2-1).
const fn source_label(kind: NavKind) -> &'static str {
    match kind {
        NavKind::Gps => "GPS",
        NavKind::Vor => "VOR",
        NavKind::Loc => "LOC",
    }
}

/// Short label for a bearing pointer source (figs. 2-33 to 2-35).
const fn bearing_label(kind: BearingKind) -> &'static str {
    match kind {
        BearingKind::Gps => "GPS",
        BearingKind::Vor => "VOR",
        BearingKind::Loc => "LOC",
        BearingKind::NearestAirport => "NRST",
        BearingKind::BestAirport => "BEST",
    }
}

/// Draws rotating bearing pointers and their separating white ring below the CDI.
pub(super) fn bearing_pointers(canvas: &mut Canvas<'_>, nav: &Nav, top_deg: f64) {
    let [first, second] = nav.bearings;
    if first.is_none() && second.is_none() {
        return;
    }
    canvas.ring(CENTRE, BEARING_RING_R, 1.5, Theme::WHITE);
    if let Some(pointer) = first.and_then(|p| p.bearing_deg) {
        single_pointer(canvas, rel_deg(pointer, top_deg));
    }
    if let Some(pointer) = second.and_then(|p| p.bearing_deg) {
        double_pointer(canvas, rel_deg(pointer, top_deg));
    }
}

/// Single-shaft cyan bearing pointer 1 on the outer compass band.
fn single_pointer(canvas: &mut Canvas<'_>, angle_deg: f32) {
    canvas.placed(CENTRE, angle_deg.to_radians(), |canvas| {
        canvas.line(
            pt(0.0, -BRG_OUTER_Y + 4.0),
            pt(0.0, -BEARING_RING_R),
            3.0,
            Theme::CYAN,
        );
        canvas.line(
            pt(0.0, BEARING_RING_R),
            pt(0.0, BRG_OUTER_Y),
            3.0,
            Theme::CYAN,
        );
        let tip = pt(0.0, -BRG_OUTER_Y);
        canvas.line(tip, pt(-10.0, -BRG_OUTER_Y + 18.0), 3.0, Theme::CYAN);
        canvas.line(tip, pt(10.0, -BRG_OUTER_Y + 18.0), 3.0, Theme::CYAN);
    });
}

/// Double-shaft cyan bearing pointer 2 on the outer compass band.
fn double_pointer(canvas: &mut Canvas<'_>, angle_deg: f32) {
    canvas.placed(CENTRE, angle_deg.to_radians(), |canvas| {
        for dx in [-4.5_f32, 4.5] {
            canvas.line(
                pt(dx, -BRG_OUTER_Y + 14.0),
                pt(dx, -BEARING_RING_R),
                2.2,
                Theme::CYAN,
            );
            canvas.line(
                pt(dx, BEARING_RING_R),
                pt(dx, BRG_OUTER_Y),
                2.2,
                Theme::CYAN,
            );
        }
        let tip = pt(0.0, -BRG_OUTER_Y);
        canvas.line(tip, pt(-12.0, -BRG_OUTER_Y + 18.0), 2.5, Theme::CYAN);
        canvas.line(tip, pt(12.0, -BRG_OUTER_Y + 18.0), 2.5, Theme::CYAN);
    });
}

/// Draws the rotating CDI needle, dots, deviation bar, TO/FROM triangle, and source/scale tags.
pub(super) fn cdi(canvas: &mut Canvas<'_>, nav: &Nav, top_deg: f64) {
    let colour = nav_colour(nav.kind);
    if let Some(course_deg) = nav.course_deg {
        let angle = rel_deg(course_deg, top_deg);
        canvas.placed(CENTRE, angle.to_radians(), |canvas| {
            // Lateral deviation scale dots.
            for slot in [-2_i8, -1, 1, 2] {
                let x = f32::from(slot) * DOT_STEP;
                canvas.ring(pt(x, 0.0), 6.0, 2.0, Theme::WHITE);
            }
            // Course arrow head and tail outside the deviation band.
            canvas.line(pt(0.0, ARROW_TIP_Y + 14.0), pt(0.0, -82.0), 4.5, colour);
            canvas.line(pt(0.0, 82.0), pt(0.0, -ARROW_TIP_Y), 4.5, colour);
            let head = [
                pt(0.0, ARROW_TIP_Y - 2.0),
                pt(-9.0, ARROW_TIP_Y + 18.0),
                pt(9.0, ARROW_TIP_Y + 18.0),
            ];
            canvas.polygon(&head, colour);
            // Deviation bar (hidden while deviation is invalid, sec. 2.3.1).
            if let Some(dev) = nav.deviation {
                let shift = (dev.clamp(-1.0, 1.0) as f32) * MAX_DEV_PX;
                canvas.line(pt(shift, -78.0), pt(shift, 78.0), 4.5, colour);
            }
            // TO/FROM triangle.
            if let Some(flag) = nav.to_from {
                let tri = match flag {
                    ToFrom::To => [pt(0.0, -58.0), pt(-10.0, -40.0), pt(10.0, -40.0)],
                    ToFrom::From => [pt(0.0, 58.0), pt(-10.0, 40.0), pt(10.0, 40.0)],
                };
                canvas.polygon(&tri, colour);
            }
        });
    }
    labels(canvas, nav, colour);
}

/// Navigation source and GPS CDI scale labels inside the compass rose (fig. 2-33).
fn labels(canvas: &mut Canvas<'_>, nav: &Nav, colour: Rgba8) {
    canvas.text(
        pt(CENTRE.x - 42.0, CENTRE.y - 76.0),
        bold(15.0, colour),
        source_label(nav.kind),
    );
    if nav.kind == NavKind::Gps
        && let Some(scale) = nav.scale
    {
        canvas.text(
            pt(CENTRE.x + 42.0, CENTRE.y - 76.0),
            bold(15.0, colour),
            scale,
        );
    }
}

/// Top-left wind speed, magnetic direction, and arrow (shifted below battery badge if shown).
pub(super) fn wind_box(canvas: &mut Canvas<'_>, wind: Wind, top_deg: f64, has_battery: bool) {
    let y = if has_battery { 40.0 } else { 6.0 };
    let rect = Rect::new(14.0, y, 128.0, 52.0);
    canvas.rounded(rect, 4.0, Some(Theme::BLACK), Some((1.5, EDGE)));
    // Wind blows *from* `from_deg`, so the arrow points *toward* `from_deg + 180°`.
    let toward = rel_deg(wind.from_deg + 180.0, top_deg);
    canvas.placed(
        pt(rect.x + 24.0, rect.centre().y),
        toward.to_radians(),
        |c| {
            c.line(pt(0.0, 12.0), pt(0.0, -4.0), 3.0, Theme::WHITE);
            let tip = [pt(0.0, -14.0), pt(-8.0, -1.0), pt(8.0, -1.0)];
            c.polygon(&tip, Theme::WHITE);
        },
    );
    let speed = format!("{:.0} KT", wind.speed_kt.max(0.0));
    canvas.text(
        pt(rect.x + 84.0, rect.y + 17.0),
        bold(17.0, Theme::WHITE),
        &speed,
    );
    let dir = whole_degrees(wind.from_deg as f32)
        .map_or_else(|| "---\u{b0}".to_owned(), |d| format!("{d:03}\u{b0}"));
    canvas.text(
        pt(rect.x + 84.0, rect.y + 37.0),
        bold(15.0, Theme::WHITE),
        &dir,
    );
}

/// Corner data boxes: distance (top-right), DTK/CRS (bottom-left), and bearing pointer badges.
pub(super) fn corner_boxes(canvas: &mut Canvas<'_>, nav: &Nav) {
    let colour = nav_colour(nav.kind);
    if let Some(nm) = nav.distance_nm.filter(|nm| nm.is_finite() && *nm >= 0.0) {
        canvas.rounded(DIST_BOX, 4.0, Some(Theme::BLACK), Some((2.0, EDGE)));
        let y = DIST_BOX.centre().y;
        canvas.text(
            pt(DIST_BOX.x + 10.0, y),
            bold(14.0, Theme::WHITE).left(),
            "DIST",
        );
        let shown = if nm < 100.0 {
            format!("{nm:.1} NM")
        } else {
            format!("{nm:.0} NM")
        };
        canvas.text(
            pt(DIST_BOX.right() - 10.0, y),
            bold(19.0, colour).right(),
            &shown,
        );
    }
    if let Some(course_deg) = nav.course_deg {
        canvas.rounded(COURSE_BOX, 4.0, Some(Theme::BLACK), Some((2.0, EDGE)));
        let y = COURSE_BOX.centre().y;
        let label = match nav.kind {
            NavKind::Gps => "DTK",
            NavKind::Vor | NavKind::Loc => "CRS",
        };
        canvas.text(
            pt(COURSE_BOX.x + 10.0, y),
            bold(14.0, Theme::WHITE).left(),
            label,
        );
        let shown = whole_degrees(course_deg as f32)
            .map_or_else(|| "---\u{b0}".to_owned(), |d| format!("{d:03}\u{b0}"));
        canvas.text(
            pt(COURSE_BOX.right() - 12.0, y),
            bold(22.0, colour).right(),
            &shown,
        );
    }
    let [first, second] = nav.bearings;
    if let Some(pointer) = first {
        bearing_badge(canvas, BRG1_BOX, pointer, false);
    }
    if let Some(pointer) = second {
        bearing_badge(canvas, BRG2_BOX, pointer, true);
    }
}

/// Small cyan badge showing a bearing pointer's arrow style and source tag.
fn bearing_badge(canvas: &mut Canvas<'_>, rect: Rect, pointer: BearingPointer, double: bool) {
    canvas.rounded(rect, 4.0, Some(Theme::BLACK), Some((2.0, Theme::CYAN)));
    let cx = rect.centre().x;
    let ay = rect.y + 15.0;
    if double {
        canvas.line(
            pt(cx - 18.0, ay - 3.0),
            pt(cx + 6.0, ay - 3.0),
            2.0,
            Theme::CYAN,
        );
        canvas.line(
            pt(cx - 18.0, ay + 3.0),
            pt(cx + 6.0, ay + 3.0),
            2.0,
            Theme::CYAN,
        );
        let tip = pt(cx + 16.0, ay);
        canvas.line(tip, pt(cx + 4.0, ay - 7.0), 2.2, Theme::CYAN);
        canvas.line(tip, pt(cx + 4.0, ay + 7.0), 2.2, Theme::CYAN);
    } else {
        canvas.line(pt(cx - 18.0, ay), pt(cx + 12.0, ay), 2.5, Theme::CYAN);
        let tip = pt(cx + 16.0, ay);
        canvas.line(tip, pt(cx + 5.0, ay - 7.0), 2.5, Theme::CYAN);
        canvas.line(tip, pt(cx + 5.0, ay + 7.0), 2.5, Theme::CYAN);
    }
    canvas.text(
        pt(cx, rect.y + 34.0),
        bold(16.0, Theme::CYAN),
        bearing_label(pointer.kind),
    );
}
