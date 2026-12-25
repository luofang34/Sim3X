//! The small window with the plan being flown: a finger scrolls it, and a touch opens its page.

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::NavPoint;

use super::super::View;
use super::super::act::{Act, ListId, Page};
use super::super::fields::to_magnetic;
use super::super::forms;
use super::super::style::{bold, compass, distance};
use super::super::symbols::{self, Ground};

/// Height of a row.
const ROW_H: f32 = 58.8;
/// From the window's left edge to the bracket of the active leg, to the end of its arms, to
/// the middle of a point's symbol, and to its name.
const ACROSS: [f32; 4] = [14.0, 28.0, 44.0, 62.0];
/// How far the course stands above the middle of its row, and the distance beneath it.
const APART: f32 = 12.0;
/// From the right edge to the end of the units.
const RIGHT: f32 = 11.0;

/// A point of the plan with the leg that ends at it.
struct Row<'a> {
    point: &'a NavPoint,
    /// True course and length, nautical miles; none for a leg that was flown.
    leg: Option<(f64, f64)>,
    active: bool,
}

/// The point the active leg comes from and all that lie ahead.
fn rows(suite: &Suite) -> Vec<Row<'_>> {
    let fms = &suite.fms;
    let guided = fms
        .guidance
        .and_then(|g| Some((g.course_deg, g.distance_nm?)));
    let Some(active) = fms.active_index().and_then(|i| fms.plan.point_flown_to(i)) else {
        // Straight to a point that is in no plan.
        let to = fms
            .leg
            .iter()
            .filter_map(|leg| leg.to.point())
            .map(|point| Row {
                point,
                leg: guided,
                active: true,
            });
        return to.collect();
    };
    let points = fms.plan.points().enumerate();
    let mut before: Option<&NavPoint> = None;
    let rows = points.skip(active.saturating_sub(1)).map(|(index, point)| {
        let from = before.replace(point);
        let between =
            from.map(|from| (from.at.course_deg(point.at), from.at.distance_nm(point.at)));
        let is_active = index == active;
        Row {
            point,
            leg: guided.filter(|_| is_active).or(between),
            active: is_active,
        }
    });
    rows.collect()
}

/// What stands beside the title, over the figures.
pub(super) const HEADING: &str = "DTK / DIST";

/// Draws it in `area`.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, id: ListId, area: Rect) {
    let rows = rows(view.suite);
    if rows.is_empty() {
        forms::nothing(ui, area, "No Flight Plan");
        return;
    }
    let place = (id, area, ROW_H);
    forms::list(ui, view.state, place, rows.len(), |ui, index, cell| {
        if let Some(shown) = rows.get(index) {
            row(ui, view, shown, cell);
        }
    });
    if let Some(active) = rows.iter().position(|row| row.active) {
        let drawn_up = view.state.scroll(id);
        let y = |index: usize| area.y + (index as f32 + 0.5) * ROW_H - drawn_up;
        let from = active.checked_sub(1).map(y);
        ui.clip(area, |ui| bracket(ui.canvas, area.x, from, y(active)));
    }
    // Dragging finds the list beneath, a touch the plan.
    ui.hit(area, Act::Show(Page::Plan));
}

fn row(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, row: &Row<'_>, cell: Rect) {
    let [_, _, symbol, name] = ACROSS;
    let y = cell.centre().y;
    let place = (pt(cell.x + symbol, y), 9.0);
    symbols::known(ui.canvas, view.db, place, row.point, Ground::Coloured);
    let [named, figures] = if row.active {
        [Theme::MAGENTA; 2]
    } else {
        [Theme::CYAN, Theme::WHITE]
    };
    let at = pt(cell.x + name, y);
    ui.canvas
        .text(at, bold(PageCaps::TITLE, named).left(), &row.point.ident);
    let course = row
        .leg
        .map(|(deg, _)| compass(to_magnetic(view.suite, deg)));
    let course = course.unwrap_or_else(|| "___".to_owned());
    let nm = row
        .leg
        .map_or_else(|| "__._".to_owned(), |(_, nm)| distance(nm));
    let style = bold(PageCaps::ROW, figures);
    let right = cell.right() - RIGHT;
    forms::measured(ui, pt(right, y - APART), style, (&course, "°M"));
    forms::measured(ui, pt(right, y + APART), style, (&nm, "NM"));
}

/// The leg that is flown, from the row at `from` to the one at `to`; an arrow alone where no
/// point stands before it.
fn bracket(c: &mut Canvas<'_>, left: f32, from: Option<f32>, to: f32) {
    let [spine, arm, ..] = ACROSS.map(|x| left + x);
    let head: [Point; 3] = [
        pt(arm + 3.0, to),
        pt(arm - 6.0, to - 5.5),
        pt(arm - 6.0, to + 5.5),
    ];
    let lower = [pt(spine, to), pt(arm - 5.0, to)];
    match from {
        Some(from) => {
            let [corner, end] = lower;
            let way = [pt(arm, from), pt(spine, from), corner, end];
            c.path(&way, 4.0, Theme::MAGENTA);
        }
        None => c.path(&lower, 4.0, Theme::MAGENTA),
    }
    c.polygon(&head, Theme::MAGENTA);
}
