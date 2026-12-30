//! The vertical speed scale, and the vertical deviation left of the altitude tape.

use sim_glass::{Canvas, FlightCaps, GroupId, LayerId, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::suite::afcs::Reference;
use sim3x_avionics::suite::nav::{Vdi, VerticalKind};
use sim3x_avionics::suite::vnav::{FULL_SCALE_FT, VnavPath};

use super::super::act::Act;
use super::super::style::{BESIDE, PLATE, flight};
use super::airspeed::crossed;
use super::{Layout, Scene};

/// The radius of the corners of the scale of the vertical deviation.
const CORNER: f32 = 6.0;
/// Height of the scale at 500, 1000 and 2000 feet per minute, pixels.
const SCALE: [(f64, f32); 4] = [(0.0, 0.0), (500.0, 43.7), (1_000.0, 87.5), (2_000.0, 117.0)];

/// Height of a vertical speed on the scale, up positive.
fn height(fpm: f64) -> f32 {
    let size = fpm.abs().min(2_000.0);
    let below = SCALE.iter().rev().find(|(at, _)| *at <= size);
    let above = SCALE.iter().find(|(at, _)| *at >= size);
    let (Some((a, low)), Some((b, high))) = (below, above) else {
        return 0.0;
    };
    let share = if b > a { (size - a) / (b - a) } else { 0.0 };
    let px = low + (high - low) * share as f32;
    if fpm < 0.0 { -px } else { px }
}

pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    speed(ui, scene);
    let tape = scene.at.altitude;
    target(ui, scene, tape);
    deviation(ui, scene, tape.x, true);
}

fn speed(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let area = scene.at.vertical;
    let middle = scene.at.centre.y;
    ui.canvas.layer(LayerId::Tapes);
    if scene.suite.sensed.air.is_none() {
        return crossed(ui, area, ("", FlightCaps::MARK));
    }
    ground(ui, area, middle);
    let end = height(2_000.0);
    ui.canvas.fill(
        Rect::new(area.x, middle - end - 1.0, 1.3, 2.0 * end + 2.0),
        Theme::WHITE,
    );
    for hundreds in 1..=20_u8 {
        // Marks every hundred to a thousand, then at each five hundred.
        if hundreds > 10 && hundreds % 5 != 0 {
            continue;
        }
        let (long, wide) = if hundreds % 5 == 0 {
            (5.0, 1.8)
        } else {
            (4.0, 1.0)
        };
        for sign in [-1.0, 1.0] {
            let y = middle - height(f64::from(hundreds) * 100.0 * sign);
            let mark = Rect::new(area.x, y - wide / 2.0, long, wide);
            ui.canvas.fill(mark, Theme::WHITE);
        }
    }
    climbed(ui, scene);
    let labels = [
        (500.0, FlightCaps::UNIT, ".5"),
        (1_000.0, FlightCaps::MARK, "1"),
        (2_000.0, FlightCaps::MARK, "2"),
    ];
    for (fpm, size, label) in labels {
        for sign in [-1.0, 1.0] {
            let y = middle - height(fpm * sign);
            let style = flight(size, Theme::WHITE).right().of(GroupId::Air);
            ui.canvas.text(pt(area.x + 19.2, y), style, label);
        }
    }
    pointers(ui, scene);
}

/// The ground of the scale. It is open at rest, where a white mark takes the pointer in.
fn ground(ui: &mut Ui<'_, '_, Act>, area: Rect, middle: f32) {
    for side in [-1.0, 1.0] {
        let shape = [
            (0.0, 0.0),
            (20.0, 10.5),
            (22.8, 12.6),
            (23.5, 15.5),
            (23.5, 123.5),
            (22.3, 126.3),
            (19.5, 127.5),
            (0.0, 127.5),
        ];
        let shape = shape.map(|(x, y)| pt(area.x + x, middle + side * y));
        ui.canvas.polygon(&shape, BESIDE);
        let rest = [
            pt(area.x + 0.7, middle),
            pt(area.x + 16.0, middle + side * 8.2),
        ];
        ui.canvas.line(rest[0], rest[1], 1.2, Theme::WHITE);
    }
}

/// A bar from the mark of rest to the pointer.
fn climbed(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let Some(air) = scene.suite.sensed.air else {
        return;
    };
    let far = height(air.vs_fpm);
    // Close to rest the pointer covers it.
    let end = far.abs() - 6.0;
    if end < 12.0 {
        return;
    }
    let shape = [
        (17.5, 8.8),
        (20.5, 10.6),
        (23.5, 13.0),
        (23.5, end),
        (17.5, end),
    ];
    let (x, middle) = (scene.at.vertical.x, scene.at.centre.y);
    let shape = shape.map(|(right, up)| pt(x + right, middle - up * far.signum()));
    ui.canvas.polygon(&shape, Theme::MAGENTA);
}

/// The vertical speed the director holds, feet per minute.
pub(super) fn held_fpm(suite: &Suite) -> Option<f64> {
    match suite.afcs.reference() {
        Some(Reference::VerticalSpeed(fpm)) => Some(fpm),
        _ => None,
    }
}

/// The vertical speed the descent of the plan asks for, feet per minute.
pub(super) fn required_fpm(suite: &Suite) -> Option<f64> {
    let descending = |path: &VnavPath| path.shown_above_ft().is_some();
    let path = suite.vnav.path.filter(descending);
    path.map(|path| path.required_fpm)
}

/// The figure of the vertical speed the director holds, above the scale, with an arrow for
/// up or down: over the figure where the pane ends beside the scale.
fn held(ui: &mut Ui<'_, '_, Act>, at: &Layout, fpm: f64) {
    let scale = at.vertical;
    if at.wide {
        let plate = Rect::new(scale.x, scale.y - HELD_H - 3.0, HELD_W, HELD_H);
        return held_on(ui, plate, true, fpm);
    }
    let high = 28.0;
    let plate = Rect::new(scale.x, scale.y - high - 3.0, 30.0, high);
    held_on(ui, plate, false, fpm);
}

/// Width and height of the plate of the figure where there is room for the arrow beside it.
pub(super) const HELD_W: f32 = 56.0;
pub(super) const HELD_H: f32 = 19.0;

/// The figure of the vertical speed the director holds on `plate`, with its arrow `beside`
/// it or over it.
pub(super) fn held_on(ui: &mut Ui<'_, '_, Act>, plate: Rect, beside: bool, fpm: f64) {
    let [size, over] = if beside {
        [FlightCaps::LABEL, 0.0]
    } else {
        [FlightCaps::UNIT, 7.0]
    };
    ui.canvas.rounded(plate, 4.0, Some(PLATE), None);
    let y = plate.centre().y;
    let style = flight(size, Theme::CYAN).right().of(GroupId::ApTargets);
    let text = format!("{:.0}", fpm.abs());
    let figure = pt(plate.right() - if beside { 4.0 } else { 1.5 }, y + over);
    ui.canvas.text(figure, style, &text);
    if fpm == 0.0 {
        return;
    }
    let (y, up) = (y - over, if fpm > 0.0 { 1.0 } else { -1.0 });
    let x = if beside {
        plate.x + 8.0
    } else {
        plate.centre().x
    };
    let neck = y - up;
    ui.canvas
        .line(pt(x, y + up * 5.5), pt(x, neck), 2.0, Theme::CYAN);
    let head = [pt(x, y - up * 6.0), pt(x - 3.5, neck), pt(x + 3.5, neck)];
    ui.canvas.polygon(&head, Theme::CYAN);
}

/// The reference, the descent asked for and the speed itself.
fn pointers(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let area = scene.at.vertical;
    let middle = scene.at.centre.y;
    let suite = scene.suite;
    let Some(air) = suite.sensed.air else { return };
    if let Some(fpm) = held_fpm(suite) {
        let y = middle - height(fpm);
        let x = area.x;
        let bug = [
            pt(x, y - 8.8),
            pt(x + 10.0, y - 8.8),
            pt(x + 10.0, y - 5.0),
            pt(x + 4.2, y),
            pt(x + 10.0, y + 5.0),
            pt(x + 10.0, y + 8.8),
            pt(x, y + 8.8),
        ];
        ui.canvas.polygon(&bug, Theme::CYAN);
        held(ui, &scene.at, fpm);
    }
    if let Some(fpm) = required_fpm(suite) {
        let y = middle - height(fpm);
        chevron(ui.canvas, pt(area.x + 2.0, y), [7.0, 7.0]);
    }
    pointer(ui, scene, air.vs_fpm);
}

/// The speed itself: a white arrow beside a page, where the pane ends beside the scale. The
/// full screen has room for a plate with the figure in it, which is empty at rest.
fn pointer(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, fpm: f64) {
    let (x, y) = (scene.at.vertical.x, scene.at.centre.y - height(fpm));
    let place = |(right, down): (f32, f32)| pt(x + right, y + down);
    if !scene.at.wide {
        let arrow = [(5.0, 0.0), (22.2, -8.2), (22.2, 8.2)].map(place);
        ui.canvas
            .edged_polygon(&arrow, Theme::WHITE, 1.6, Theme::BLACK);
        return;
    }
    let plate = [
        (5.6, 0.0),
        (24.0, -11.0),
        (66.4, -11.0),
        (66.4, 11.0),
        (24.0, 11.0),
    ];
    ui.canvas.polygon(&plate.map(place), Theme::BLACK);
    if fpm.abs() >= 100.0 {
        let style = flight(FlightCaps::MARK, Theme::WHITE)
            .right()
            .of(GroupId::Air);
        let text = format!("{:.0}", (fpm / 50.0).round() * 50.0);
        ui.canvas.text(place((63.5, 0.0)), style, &text);
    }
}

/// An open magenta chevron pointing left, whose ends lie `right` of its tip and `aside`,
/// above it and below.
pub(super) fn chevron(c: &mut Canvas<'_>, tip: Point, [right, aside]: [f32; 2]) {
    let shape = [
        pt(tip.x + right, tip.y - aside),
        tip,
        pt(tip.x + right, tip.y + aside),
    ];
    c.path(&shape, 4.4, Theme::BLACK);
    c.path(&shape, 2.6, Theme::MAGENTA);
}

/// The deviations from a descent of the plan and from a glide slope or a glidepath, each
/// with its own mark on the one scale, which ends at `right`: `joined` to the tape there, or
/// by itself.
pub(super) fn deviation(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, right: f32, joined: bool) {
    let suite = scene.suite;
    let path = suite.vnav.path.and_then(|path| path.shown_above_ft());
    let profile = path.map(|above| -above / FULL_SCALE_FT);
    let signal = suite.nav.vdi;
    if super::unusual(suite) || (profile.is_none() && signal.is_none()) {
        return;
    }
    let middle = scene.at.centre.y;
    ui.canvas.layer(LayerId::Tapes);
    let column = Rect::new(right - 20.0, middle - 119.5, 20.0, 219.0);
    let head = deviation_ground(ui, column, joined);
    let x = column.x + 9.7;
    ui.canvas.fill(
        Rect::new(column.x, middle - 0.6, column.w, 1.2),
        Theme::WHITE,
    );
    for dot in [-2.0_f32, -1.0, 1.0, 2.0] {
        ui.canvas
            .ring(pt(x, middle + dot * 40.0), 4.8, 1.2, Theme::WHITE);
    }
    let (letter, colour) = match (signal, profile) {
        (Some(vdi), _) if !vdi.preview => ("G", signal_colour(vdi)),
        (_, Some(_)) => ("V", Theme::MAGENTA),
        _ => ("G", Theme::WHITE),
    };
    ui.canvas.text(
        pt(x, head.centre().y),
        flight(FlightCaps::LABEL, colour),
        letter,
    );
    let y = |up: f64| middle - (up as f32).clamp(-1.1, 1.1) * 80.0;
    if let Some(vdi) = signal {
        match vdi.up {
            Some(up) => diamond(ui, pt(x, y(up)), signal_colour(vdi)),
            None => lost(ui, pt(x, middle), vdi.kind),
        }
    }
    if let Some(up) = profile {
        chevron(ui.canvas, pt(column.x + 5.0, y(up)), [10.0, 10.2]);
    }
}

/// The ground of the scale in `column`, round where the tape it is `joined` to does not
/// carry it on, and darker behind the letter. Returns that part.
fn deviation_ground(ui: &mut Ui<'_, '_, Act>, column: Rect, joined: bool) -> Rect {
    let beyond = if joined { CORNER } else { 0.0 };
    let whole = Rect::new(column.x, column.y, column.w + beyond, column.h);
    let (head, rest) = column.split_top(19.5);
    for (part, ground) in [(head, PLATE), (rest, BESIDE)] {
        ui.canvas
            .clipped(part, |c| c.rounded(whole, CORNER, Some(ground), None));
    }
    head
}

fn signal_colour(vdi: Vdi) -> Rgba8 {
    match vdi.kind {
        _ if vdi.preview => Theme::WHITE,
        VerticalKind::Glideslope => Theme::GREEN,
        VerticalKind::Glidepath => Theme::MAGENTA,
    }
}

/// The mark of a glide slope or a glidepath.
fn diamond(ui: &mut Ui<'_, '_, Act>, at: Point, colour: Rgba8) {
    let shape = [
        pt(at.x, at.y - 7.0),
        pt(at.x + 6.5, at.y),
        pt(at.x, at.y + 7.0),
        pt(at.x - 6.5, at.y),
    ];
    ui.canvas.polygon(&shape, colour);
}

/// The words for guidance that ought to be there.
fn lost(ui: &mut Ui<'_, '_, Act>, at: Point, kind: VerticalKind) {
    let words = match kind {
        VerticalKind::Glideslope => "NO\nGS",
        VerticalKind::Glidepath => "NO\nGP",
    };
    let plate = Rect::centred(at, 18.0, 30.0);
    ui.canvas.fill(plate, Theme::BLACK);
    ui.lines(plate, words, flight(FlightCaps::UNIT, Theme::YELLOW));
}

/// The altitude a vertical profile descends to, over the selected altitude above `tape`.
pub(super) fn target(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, tape: Rect) {
    let Some(path) = scene.suite.vnav.path else {
        return;
    };
    if super::unusual(scene.suite) {
        return;
    }
    let plate = Rect::new(tape.x + 43.5, tape.y - 56.0, 78.0, 19.5);
    ui.canvas.layer(LayerId::Tapes);
    ui.canvas.rounded(plate, 8.0, Some(PLATE), None);
    let text = format!("{:.0}", path.target_ft);
    ui.canvas.runs(
        plate.centre(),
        sim_glass::Align::Centre,
        &[
            (
                flight(FlightCaps::MARK, Theme::MAGENTA).of(GroupId::Nav),
                &text,
            ),
            (flight(FlightCaps::FINE, Theme::MAGENTA), "FT"),
        ],
    );
}
