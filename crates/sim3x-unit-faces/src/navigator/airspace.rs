//! The pages with airspaces (sec. 12.8).

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{
    AirspaceSector, AirspaceStatus, AirspaceView, AirspacesView, InfoTouch, NearestTouch, Touch,
};

use super::entries::{self, ROWS, TITLE, frame, row, shown};
use super::keys::{Key, Look};
use super::measured::measured;
use super::settings::title;
use super::signs::body;
use super::writing::Writing;
use crate::faces::bold;

/// How wide the part of a row is that tells how the airspace stands to the aircraft.
const STATUS: f32 = 116.0;
/// How far the ring reaches round the class of an airspace.
const RING: f32 = 21.0;
/// An airspace on its own page: its name, how it stands, who controls it and how high it is.
const NAMED: Rect = Rect::new(76.0, 30.0, 388.0, 66.0);
const CONTACT: Rect = Rect::new(76.0, 98.0, 388.0, 30.0);
const LIMITS: Rect = Rect::new(76.0, 130.0, 388.0, 28.0);
/// Its two keys.
const KEYS: Rect = Rect::new(108.0, 168.0, 324.0, 76.0);

/// The parts of a row: which airspace it is, and how it stands.
fn columns(row: Rect) -> [Rect; 2] {
    let inside = row.inset(3.0);
    let (named, status) = inside.split_left(inside.w - STATUS);
    [named, status]
}

pub(super) fn of_list(page: &AirspacesView) -> Vec<Key> {
    let lines = shown(&page.lines);
    lines
        .map(|(nth, _)| {
            let [named, _] = columns(row(ROWS, page.lines.len(), nth));
            let touch = Touch::Nearest(NearestTouch::Airspace(nth));
            Key::new(named, Look::Bare, touch)
        })
        .collect()
}

pub(super) fn list(canvas: &mut Canvas<'_>, page: &AirspacesView) {
    let [named, status] = columns(row(ROWS, 1, 0));
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    canvas.text_fitted(TITLE, style, named.w, AirspacesView::TITLE);
    let small = bold(PageCaps::SMALL, Theme::LABEL);
    let at = pt(status.centre().x, TITLE.y);
    canvas.text(at, small, AirspacesView::STATUS);
    if let Some(none) = page.none {
        let style = bold(PageCaps::ROW, Theme::WHITE);
        canvas.text_fitted(ROWS.centre(), style, ROWS.w, none.as_str());
    }
    for (nth, near) in shown(&page.lines) {
        let row = row(ROWS, page.lines.len(), nth);
        frame(canvas, row);
        let [named, status] = columns(row);
        body(canvas, named);
        name(canvas, named, &near.sector, 0.3);
        stands(canvas, status.centre(), (near.status, near.entry_s));
    }
}

/// The name of an airspace in `place`, as far down as the share `down` of it, and its class in a
/// ring at the right end.
fn name(canvas: &mut Canvas<'_>, place: Rect, sector: &AirspaceSector, down: f32) {
    let ring = pt(place.right() - RING - 8.0, place.centre().y);
    let left = place.x + 8.0;
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    let room = ring.x - RING - 6.0 - left;
    let at = pt(left, place.y + place.h * down);
    canvas.text_fitted(at, style, room, sector.name.as_str());
    let words = sector.sign.as_str();
    // The figures have two of them: B in a whole ring and D in a dotted one.
    if words == "CL D" {
        dotted(canvas, ring, Theme::CYAN);
    } else {
        canvas.ring(ring, RING, 1.5, Theme::CYAN);
    }
    let small = bold(PageCaps::SMALL, Theme::CYAN);
    canvas.text_fitted(ring, small, RING * 2.0 - 8.0, words);
}

fn dotted(canvas: &mut Canvas<'_>, centre: Point, colour: Rgba8) {
    const DOTS: u8 = 20;
    let step = std::f32::consts::TAU / f32::from(DOTS);
    for nth in 0..DOTS {
        canvas.arc(
            centre,
            RING,
            [step * f32::from(nth), step * 0.5],
            1.5,
            colour,
        );
    }
}

/// How an airspace stands to the aircraft, in two lines about `middle`.
fn stands(
    canvas: &mut Canvas<'_>,
    middle: Point,
    (status, entry_s): (AirspaceStatus, Option<f64>),
) {
    let entry = entry_s.map_or_else(String::new, clock);
    let [upper, lower] = match status {
        AirspaceStatus::Inside => ["Inside of", "airspace"],
        AirspaceStatus::Ahead => [entry.as_str(), "Ahead"],
        AirspaceStatus::AheadAndNear => ["Ahead", "< 2 NM"],
        AirspaceStatus::Near => ["Within", "2 NM"],
    };
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    for (up, words) in [(-10.0, upper), (10.0, lower)] {
        measured(
            canvas,
            pt(middle.x, middle.y + up),
            style,
            STATUS - 8.0,
            words,
        );
    }
}

/// Seconds as minutes and seconds.
fn clock(seconds: f64) -> String {
    let seconds = seconds.round().max(0.0) as u32;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub(super) fn of_one(page: &AirspaceView) -> Vec<Key> {
    let place = |column| KEYS.cell([2, 1], [column, 0], 24.0);
    let key = |column, words, touch| Key::words(place(column), words, Touch::Info(touch));
    vec![
        key(0, AirspaceView::FREQUENCIES, InfoTouch::Frequencies).working(page.has_frequencies),
        key(1, "Preview", InfoTouch::Preview),
    ]
}

pub(super) fn one(canvas: &mut Canvas<'_>, page: &AirspaceView, writing: &Writing) {
    title(canvas, AirspaceView::TITLE);
    for part in [NAMED, CONTACT, LIMITS] {
        frame(canvas, part);
    }
    let [named, status] = columns(NAMED);
    name(canvas, named, &page.sector, 0.5);
    let ends = [status.y + 2.0, status.bottom() - 2.0].map(|y| pt(status.x, y));
    canvas.path(&ends, entries::EDGE, Theme::RULE);
    let label = bold(PageCaps::SMALL, Theme::LABEL);
    let at = status.centre();
    canvas.text(pt(at.x, status.y + 8.0), label, AirspacesView::STATUS);
    if let Some(standing) = page.standing {
        stands(canvas, pt(at.x, at.y + 6.0), standing);
    }
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let at = pt(CONTACT.x + 11.0, CONTACT.centre().y);
    canvas.text_fitted(at, style.left(), CONTACT.w - 22.0, page.contact.as_str());
    let [floor, ceiling] = page.sector.limits_ft;
    for (nth, (words, feet)) in AirspaceView::LIMITS
        .into_iter()
        .zip([ceiling, floor])
        .enumerate()
    {
        let half = LIMITS.cell([2, 1], [nth, 0], 0.0);
        let y = half.centre().y;
        canvas.text(pt(half.x + 11.0, y), label.left(), words);
        let height = if feet > 0.0 {
            writing.height(feet)
        } else {
            AirspaceView::GROUND.to_owned()
        };
        measured(
            canvas,
            pt(half.right() - 11.0, y),
            style.right(),
            100.0,
            &height,
        );
    }
}
