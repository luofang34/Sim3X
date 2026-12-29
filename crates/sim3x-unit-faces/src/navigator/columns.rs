//! The figures beside the points of the plan, and the page on which they are chosen
//! (190-01004-03 Rev. P, sec. 4.3.6).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_lines::Height;
use sim3x_navigator::{ColumnTouch, LegAltitude, PlanColumn, PlanTouch, PlanValue, Touch};

use super::entries::title;
use super::keys::{Key, Look};
use super::measured::measured;
use super::writing::{Writing, angle, duration, in_lines, time_of_day};
use crate::faces::bold;

/// Where the figures stand in a row, and how wide they can be.
pub(super) const VALUES: [f32; 2] = [334.0, 126.0];
/// How far under the top of the key of a point their middles are.
const LINES: [f32; 2] = [19.0, 48.0];
/// How far the bars of an altitude are from its middle, and the two values between them.
const BAR: f32 = 13.0;
const APART: f32 = 6.5;
/// The keys of fig. 4-54, and the names over them.
const RESTORE: Rect = Rect::new(106.0, 125.0, 120.0, 72.0);
const FIELDS: Rect = Rect::new(275.0, 88.0, 184.0, 138.0);
const NAMES: Point = pt(367.0, 66.0);

/// The two columns as the figures name them.
pub(super) fn names(columns: [PlanColumn; 2]) -> String {
    columns.map(PlanColumn::letters).join(" / ")
}

pub(super) fn keys(columns: [PlanColumn; 2]) -> Vec<Key> {
    let touch = |touch| Touch::Plan(PlanTouch::Column(touch));
    let restore = Key::words(
        RESTORE,
        in_lines("Restore Defaults"),
        touch(ColumnTouch::Restore),
    );
    let fields = columns.into_iter().enumerate().map(|(nth, column)| {
        let name = format!("Data Field {}", nth.saturating_add(1));
        let look = Look::Value(name, column.letters().to_owned());
        let place = FIELDS.cell([1, 2], [0, nth], 4.0);
        Key::new(place, look, touch(ColumnTouch::Field(nth)))
    });
    [restore].into_iter().chain(fields).collect()
}

pub(super) fn draw(canvas: &mut Canvas<'_>, columns: [PlanColumn; 2]) {
    title(canvas, "Configure Flight Plan Data Fields");
    let style = bold(PageCaps::DIALLED, Theme::DISABLED);
    canvas.text_fitted(NAMES, style, FIELDS.w, &names(columns));
}

/// Those of a point whose key has its `top` there. They are magenta where the aircraft flies to
/// it, besides an altitude, to which nothing guides it (table 4-1 and fig. 4-47).
pub(super) fn figures(
    canvas: &mut Canvas<'_>,
    top: f32,
    values: &[PlanValue; 2],
    is_next: bool,
    writing: &Writing,
) {
    let [x, wide] = VALUES;
    let colour = if is_next {
        Theme::MAGENTA
    } else {
        Theme::WHITE
    };
    for (value, line) in values.iter().zip(LINES) {
        let at = pt(x + wide, top + line);
        let written = match value {
            PlanValue::Angle(value) => angle(*value),
            PlanValue::Distance(value) => writing.distance_or_dashes(*value),
            PlanValue::Duration(value) => duration(*value),
            PlanValue::Time(value) => time_of_day(*value),
            PlanValue::Height(value) => writing.height_or_dashes(value.map(Height::get)),
            PlanValue::Altitude(Some(value)) => {
                altitude(canvas, at, value, writing);
                continue;
            }
            PlanValue::Altitude(None) => writing.height_or_dashes(None),
        };
        let style = bold(PageCaps::TITLE, colour).right();
        measured(canvas, at, style, wide - 6.0, &written);
    }
}

/// An altitude with its middle at the left of `at`. A bar under it is one to stay over, and a bar
/// over it one to stay under (fig. 4-48).
fn altitude(canvas: &mut Canvas<'_>, at: Point, value: &LegAltitude, writing: &Writing) {
    let [_, wide] = VALUES;
    let room = wide - 6.0;
    let write = |canvas: &mut Canvas<'_>, size, y, height: Height| {
        let style = bold(size, Theme::WHITE).right();
        let written = writing.height(height.get());
        measured(canvas, pt(at.x, y), style, room, &written);
    };
    match *value {
        LegAltitude::At(height)
        | LegAltitude::AtOrAbove(height)
        | LegAltitude::AtOrBelow(height) => {
            write(canvas, PageCaps::TITLE, at.y, height);
        }
        LegAltitude::Between(low, high) => {
            write(canvas, PageCaps::SMALL, at.y - APART, high);
            write(canvas, PageCaps::SMALL, at.y + APART, low);
        }
    }
    let [is_over, is_under] = match value {
        LegAltitude::At(_) | LegAltitude::Between(..) => [true, true],
        LegAltitude::AtOrAbove(_) => [false, true],
        LegAltitude::AtOrBelow(_) => [true, false],
    };
    for (is_there, y) in [(is_over, at.y - BAR), (is_under, at.y + BAR)] {
        if is_there {
            canvas.line(pt(at.x - room, y), pt(at.x, y), 1.5, Theme::WHITE);
        }
    }
}
