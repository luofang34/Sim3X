//! User-defined holding-pattern editor with live racetrack preview.

use sim_glass::{PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};
use sim3x_avionics::legs::Side;

use super::super::View;
use super::super::act::{Act, HoldAct, NumberFor};
use super::super::forms::{self, Tile};
use super::super::state::{HoldDraft, HoldLegs, HoldTarget, HoldWay};
use super::super::style::{bold, compass};

/// Window size for the Hold editor popup, pixels.
pub(super) const SIZE: [f32; 2] = [520.0, 560.0];
/// Height of the live racetrack preview panel, pixels.
const PREVIEW_H: f32 = 196.0;
/// Height of the control grid below the preview, pixels.
const GRID_H: f32 = 216.0;
/// Racetrack turn radius relative to straight leg length.
const TURN_RATIO: f64 = 0.28;
/// Segments sampled along each half-circle turn arc.
const ARC_STEPS: usize = 16;

/// Draws the Hold editor popup inside `window`.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let Some(draft) = view.state.hold.as_ref() else {
        let inside = ui.window(window, "Hold", Some(Act::Nothing));
        forms::nothing(ui, inside, "No hold selected");
        return;
    };
    let inside = ui.window(window, &draft.title(), Some(Act::Nothing));
    let (preview_at, rest) = inside.split_top(PREVIEW_H);
    preview(ui, preview_at, draft, view.suite.flight.variation_deg);
    let (grid_at, foot_area) = rest.split_top(GRID_H);
    controls(ui, grid_at, draft);
    footer(ui, view, foot_area, draft);
}

fn controls(ui: &mut Ui<'_, '_, Act>, area: Rect, draft: &HoldDraft) {
    let course = format!("{}°M", compass(draft.course_deg));
    let way = match draft.way {
        HoldWay::Inbound => "Inbound",
        HoldWay::Outbound => "Outbound",
    };
    let legs = match draft.legs {
        HoldLegs::Time => "Time",
        HoldLegs::Distance => "Distance",
    };
    let (length_label, length_val, length_num) = match draft.legs {
        HoldLegs::Time => ("Leg Time", draft.format_time(), NumberFor::HoldTime),
        HoldLegs::Distance => (
            "Leg Distance",
            format!("{:.1} NM", draft.leg_nm),
            NumberFor::HoldDistance,
        ),
    };
    let turn = match draft.turn {
        Side::Right => "Right",
        Side::Left => "Left",
    };
    let tiles = vec![
        Tile::new("Course", Act::Hold(HoldAct::Edit(NumberFor::HoldCourse))).value(course),
        Tile::new("Direction", Act::Hold(HoldAct::ToggleWay)).value(way),
        Tile::new("Leg Mode", Act::Hold(HoldAct::ToggleLegs)).value(legs),
        Tile::new(length_label, Act::Hold(HoldAct::Edit(length_num))).value(length_val),
        Tile::new("Turn Direction", Act::Hold(HoldAct::ToggleTurn)).value(turn),
        Tile::new("EFC Time", Act::Hold(HoldAct::Edit(NumberFor::HoldEfc)))
            .value(draft.format_efc()),
    ];
    let inner = Rect::new(area.x, area.y + 8.0, area.w, area.h - 12.0);
    let row_h = (inner.h - forms::GAP * 2.0) / 3.0;
    forms::grid(ui, inner, 2, row_h, tiles);
}

fn footer(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, draft: &HoldDraft) {
    let worked = view.state.worked_on();
    let open = worked.is_open(view.suite);
    let capable = worked
        .flown(view.suite)
        .is_some_and(|flown| flown.flies_procedures);
    let action_label = if matches!(draft.target, HoldTarget::PlanLeg(_)) {
        "Load Hold"
    } else {
        "Activate Hold"
    };
    let (note_at, buttons) = area.split_top(30.0);
    if !capable {
        ui.canvas.text_fitted(
            note_at.centre(),
            bold(PageCaps::LABEL, Theme::YELLOW),
            note_at.w - 16.0,
            "Requires navigator or OwnProcedures::All",
        );
    }
    let tiles = vec![
        Tile::new("Cancel", Act::Close),
        Tile::new(action_label, Act::Hold(HoldAct::Load))
            .selected(open && capable)
            .enabled(open && capable),
    ];
    let strip = Rect::new(buttons.x, buttons.y + 4.0, buttons.w, 52.0);
    forms::grid(ui, strip, 2, 52.0, tiles);
}

/// Draws a north-up racetrack preview with a solid inbound leg and dashed outbound/turns.
fn preview(ui: &mut Ui<'_, '_, Act>, area: Rect, draft: &HoldDraft, variation_deg: f64) {
    let box_rect = Rect::new(area.x + 2.0, area.y + 4.0, area.w - 4.0, area.h - 8.0);
    ui.canvas
        .rounded(box_rect, 6.0, Some(Theme::BLACK), Some((1.5, Theme::EDGE)));
    let inbound_rad = (draft.inbound_deg() + variation_deg).to_radians();
    let in_vec = [inbound_rad.sin(), inbound_rad.cos()];
    let sign = match draft.turn {
        Side::Right => 1.0_f64,
        Side::Left => -1.0_f64,
    };
    let right_vec = [sign * inbound_rad.cos(), -sign * inbound_rad.sin()];
    let pts = racetrack_points(in_vec, right_vec);
    let mapper = Mapper::fit(&pts, box_rect.inset(26.0));
    let dashed: Vec<Point> = pts.iter().copied().skip(1).map(|p| mapper.map(p)).collect();
    draw_dashed(ui, &dashed, 2.5, Theme::CYAN);
    let fix = mapper.map([0.0, 0.0]);
    let [in_x, in_y] = in_vec;
    let in_start = mapper.map([-in_x, -in_y]);
    ui.canvas.line(in_start, fix, 3.5, Theme::MAGENTA);
    draw_arrow(ui, in_start, fix, Theme::MAGENTA);
    draw_fix(ui, fix, &draft.label, mapper.map(in_vec));
    let north = pt(box_rect.right() - 22.0, box_rect.y + 20.0);
    ui.canvas
        .text(north, bold(PageCaps::LABEL, Theme::LABEL), "N");
    ui.canvas.line(
        pt(north.x, north.y + 10.0),
        pt(north.x, north.y + 24.0),
        1.5,
        Theme::LABEL,
    );
    let caption = format!("Hold {} of {}", draft.side(), draft.label);
    let foot = pt(box_rect.centre().x, box_rect.bottom() - 12.0);
    ui.canvas.text_fitted(
        foot,
        bold(PageCaps::LABEL, Theme::WHITE),
        box_rect.w - 20.0,
        &caption,
    );
}

/// Samples racetrack local coordinates `(east, north)`: `[in_start, fix, turn1..., out_end, turn2...]`.
fn racetrack_points([in_x, in_y]: [f64; 2], [rx, ry]: [f64; 2]) -> Vec<[f64; 2]> {
    let add = |[ax, ay]: [f64; 2], [bx, by]: [f64; 2], s: f64| [ax + bx * s, ay + by * s];
    let in_vec = [in_x, in_y];
    let right_vec = [rx, ry];
    let mut pts = Vec::with_capacity(ARC_STEPS * 2 + 4);
    pts.push([-in_x, -in_y]);
    pts.push([0.0, 0.0]);
    let c1 = [TURN_RATIO * rx, TURN_RATIO * ry];
    for step in 1..=ARC_STEPS {
        let theta = std::f64::consts::PI * (step as f64 / ARC_STEPS as f64);
        let p = add(
            add(c1, right_vec, -TURN_RATIO * theta.cos()),
            in_vec,
            TURN_RATIO * theta.sin(),
        );
        pts.push(p);
    }
    let c2 = add(c1, in_vec, -1.0);
    for step in 0..=ARC_STEPS {
        let theta = std::f64::consts::PI * (step as f64 / ARC_STEPS as f64);
        let p = add(
            add(c2, right_vec, TURN_RATIO * theta.cos()),
            in_vec,
            -TURN_RATIO * theta.sin(),
        );
        pts.push(p);
    }
    pts
}

struct Mapper {
    centre: [f64; 2],
    scale: f64,
    origin: Point,
}

impl Mapper {
    fn fit(pts: &[[f64; 2]], rect: Rect) -> Self {
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for &[px, py] in pts {
            min_x = min_x.min(px);
            max_x = max_x.max(px);
            min_y = min_y.min(py);
            max_y = max_y.max(py);
        }
        let span_x = (max_x - min_x).max(0.1);
        let span_y = (max_y - min_y).max(0.1);
        let scale = (f64::from(rect.w) / span_x).min(f64::from(rect.h) / span_y);
        Self {
            centre: [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5],
            scale,
            origin: rect.centre(),
        }
    }

    fn map(&self, [px, py]: [f64; 2]) -> Point {
        let [cx, cy] = self.centre;
        pt(
            self.origin.x + ((px - cx) * self.scale) as f32,
            self.origin.y - ((py - cy) * self.scale) as f32,
        )
    }
}

fn draw_dashed(ui: &mut Ui<'_, '_, Act>, pts: &[Point], width: f32, colour: Rgba8) {
    let mut carry = false;
    for pair in pts.windows(2) {
        if let [a, b] = pair {
            if !carry {
                ui.canvas.line(*a, *b, width, colour);
            }
            carry = !carry;
        }
    }
}

fn draw_arrow(ui: &mut Ui<'_, '_, Act>, from: Point, to: Point, colour: Rgba8) {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let [ux, uy] = [dx / len, dy / len];
    let mid = pt(from.x + dx * 0.55, from.y + dy * 0.55);
    let head = [
        pt(mid.x + ux * 6.0, mid.y + uy * 6.0),
        pt(mid.x - ux * 6.0 - uy * 5.0, mid.y - uy * 6.0 + ux * 5.0),
        pt(mid.x - ux * 6.0 + uy * 5.0, mid.y - uy * 6.0 - ux * 5.0),
    ];
    ui.canvas.polygon(&head, colour);
}

fn draw_fix(ui: &mut Ui<'_, '_, Act>, fix: Point, label: &str, ahead: Point) {
    ui.canvas.disc(fix, 5.0, Theme::WHITE);
    ui.canvas.ring(fix, 6.5, 1.5, Theme::MAGENTA);
    let dx = ahead.x - fix.x;
    let dy = ahead.y - fix.y;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let at = pt(fix.x + (dx / len) * 20.0, fix.y + (dy / len) * 16.0);
    ui.canvas
        .text(at, bold(PageCaps::LABEL, Theme::CYAN), label);
}
