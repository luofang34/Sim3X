//! The picture of a way before it is flown (fig. 4-26, 4-70 and 6-20). The map has no ground: nobody
//! tells the unit what lies there.

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    CourseView, HoldView, PreviewCorner, PreviewLine, PreviewMap, PreviewMark, PreviewOf,
    PreviewRow, PreviewView, ProcedureKind, RowKind, SelectionView,
};

use super::entries::shown;
use super::measured::{leg_end, measured};
use super::procedures;
use super::signs::{fix_disc, room, symbol};
use super::slider::Window;
use super::writing::course;
use crate::faces::bold;

/// The list and the map of the plan, and those of an airway, of a procedure and of a hold.
pub(crate) const PLAN: [Rect; 2] = [
    Rect::new(74.0, 29.0, 168.0, 220.8),
    Rect::new(248.0, 29.0, 230.0, 220.8),
];
pub(crate) const AIRWAY: [Rect; 2] = [
    Rect::new(74.0, 29.0, 124.0, 220.8),
    Rect::new(202.0, 29.0, 276.0, 220.8),
];
/// How much of the list stands over its rows, where that has a heading.
const SEQUENCE: f32 = 20.0;
/// Where the title stands.
const TITLE: f32 = 14.0;
/// How far from the end of a row the last sign in it stands, and that of the point where the
/// points of an approach have a disc behind it (fig. 6-20).
const SIGN: f32 = 14.0;
const BEFORE_DISC: f32 = 34.0;
/// How wide the line of a leg is, and that of the one being flown.
const LEG: f32 = 2.0;
const ACTIVE: f32 = 3.5;
/// The words at a point, from it: beside its symbol.
const BESIDE: f32 = 11.0;
const PLATE: f32 = 17.0;
/// The room round the aircraft, however it is turned: not so much that no side is left for the name
/// of a point under it.
const AIRCRAFT: f32 = 2.0 * BESIDE - 0.2;
/// The disc of a place that has no symbol.
const PLACE: f32 = 3.0;

/// The list and the map.
const fn parts(of: &PreviewOf) -> [Rect; 2] {
    match of {
        PreviewOf::Plan | PreviewOf::Stored(_) | PreviewOf::Waypoint(_) => PLAN,
        PreviewOf::Airway { .. } | PreviewOf::Procedure(_) | PreviewOf::Hold(..) => AIRWAY,
    }
}

/// The list has the legs in their order, under a title that says so.
const fn is_sequence(of: &PreviewOf) -> bool {
    !matches!(
        of,
        PreviewOf::Plan | PreviewOf::Stored(_) | PreviewOf::Waypoint(_)
    )
}

/// The window of the list, whose slider stands between it and the map. No figure has a list that is
/// too long for it: that is assumed.
pub(super) fn window(page: &PreviewView) -> Window {
    let [list, _] = parts(&page.of);
    let mut rows = list.inset(3.0);
    if is_sequence(&page.of) {
        rows = rows.split_top(SEQUENCE).1;
    }
    Window {
        rows,
        gap: 0.0,
        beside: 3.5,
    }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &PreviewView) {
    let [list, map] = parts(&page.of);
    let title = match &page.of {
        PreviewOf::Plan | PreviewOf::Stored(_) => PreviewView::TITLE.to_owned(),
        PreviewOf::Waypoint(waypoint) => format!("{} Preview", waypoint.ident.as_str()),
        PreviewOf::Procedure(_) => String::new(),
        PreviewOf::Hold(..) => HoldView::TITLE.to_owned(),
        PreviewOf::Airway {
            airway,
            entry,
            exit,
        } => {
            let parts = [entry.ident.as_str(), airway.as_str(), exit.as_str()];
            parts.join(".")
        }
    };
    let style = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(pt(274.0, TITLE), style, 380.0, &title);
    if let Some(chosen) = &page.procedure {
        procedures::chosen(canvas, pt(274.0, TITLE), 380.0, chosen);
    }
    rows(canvas, page, list);
    canvas.fill(map, Theme::BLACK);
    if let Some(shown) = &page.map {
        canvas.clipped(map, |canvas| chart(canvas, page, shown, map));
    }
    canvas.rounded(map, 0.0, None, Some((1.0, Theme::RULE)));
}

fn rows(canvas: &mut Canvas<'_>, page: &PreviewView, list: Rect) {
    canvas.rounded(list, 5.0, Some(Theme::BLACK), Some((1.5, Theme::EDGE)));
    let is_sequence = is_sequence(&page.of);
    if is_sequence {
        let (head, _) = list.inset(3.0).split_top(SEQUENCE);
        let style = bold(PageCaps::LABEL, Theme::LABEL);
        canvas.text_fitted(head.centre(), style, head.w, PreviewView::SEQUENCE);
    }
    let is_approach = |shown: &SelectionView| shown.kind == ProcedureKind::Approach;
    let has_discs = page.procedure.as_ref().is_some_and(is_approach);
    let sign = if has_discs { BEFORE_DISC } else { SIGN };
    let rows = window(page).rows;
    for (nth, line) in shown(&page.lines) {
        let place = rows.cell([1, page.of.rows_in_view()], [0, nth], 0.0);
        let PreviewLine {
            row,
            course: flown,
            procedure,
        } = line;
        if let (RowKind::Procedure(kind), Some(loaded)) = (row.kind, &procedure) {
            procedures::over_points(canvas, place, kind, loaded);
            continue;
        }
        let at = pt(place.x + 5.0, place.centre().y);
        let room = place.w - sign - 20.0;
        if is_sequence {
            in_sequence(canvas, at, room, &row, flown.as_ref());
        } else if let Some(flown) = &flown {
            // Smaller than the name of a waypoint, so that there is a gap between the two lines.
            let [upper, lower] = [PageCaps::SMALL, PageCaps::LABEL];
            let style = bold(upper, Theme::WHITE).left();
            canvas.text_fitted(pt(at.x, at.y - 7.6), style, room, &course(flown));
            let style = bold(lower, colour(&row)).left();
            leg_end(
                canvas,
                pt(at.x, at.y + 6.6),
                style,
                room,
                row.ident.as_str(),
            );
        } else {
            let style = bold(PageCaps::ROW, colour(&row)).left();
            leg_end(canvas, at, style, room, row.ident.as_str());
        }
        if let (RowKind::Waypoint(kind), false) = (row.kind, is_sequence && row.is_arc) {
            symbol(canvas, pt(place.right() - sign, at.y), kind);
        }
        if let Some(fix) = row.fix.filter(|_| has_discs) {
            fix_disc(canvas, pt(place.right() - SIGN, at.y), fix, Theme::MAGENTA);
        }
    }
}

/// A row of a sequence has one line, and names an arc and a hold and not the points where they
/// end (fig. 6-6 and 6-20).
fn in_sequence(
    canvas: &mut Canvas<'_>,
    at: Point,
    room: f32,
    row: &PreviewRow,
    flown: Option<&CourseView>,
) {
    let style = bold(PageCaps::ROW, colour(row)).left();
    match flown {
        _ if row.kind == RowKind::Hold => {
            canvas.text_fitted(at, style, room, PreviewView::HOLD);
        }
        _ if row.is_arc => canvas.text_fitted(at, style, room, PreviewView::ARC),
        Some(flown) if row.ident.is_empty() => {
            canvas.text_fitted(at, style, room, &course(flown));
        }
        _ => leg_end(canvas, at, style, room, row.ident.as_str()),
    }
}

const fn colour(row: &PreviewRow) -> sim_glass::Rgba8 {
    if row.is_active {
        Theme::MAGENTA
    } else {
        Theme::WHITE
    }
}

/// Everything on the map.
fn chart(canvas: &mut Canvas<'_>, page: &PreviewView, shown: &PreviewMap, map: Rect) {
    let [wide, _] = page.of.window();
    let scale = map.w / wide;
    let middle = map.centre();
    let at = |[east, north]: [f32; 2]| pt(middle.x + east * scale, middle.y - north * scale);
    lines(canvas, &shown.corners, at);
    let marks = || shown.marks.iter().flatten();
    for mark in marks() {
        match mark.point.kind {
            RowKind::Waypoint(kind) => symbol(canvas, at(mark.at), kind),
            // An altitude has only its plate.
            RowKind::Leg => {}
            _ => canvas.disc(at(mark.at), PLACE, Theme::FOCUS),
        }
    }
    if let Some((place, track)) = shown.aircraft {
        let turned = track.map_or(0.0, |track| track.get().to_radians()) as f32;
        canvas.placed(at(place), turned, aircraft);
    }
    // The words of a point are left out where those of another stand already, and where they would
    // cover its sign and seem to belong to it. Every sign is smaller than the gap to its own words.
    let mut taken = vec![north(canvas, map), length(canvas, map, scale, shown)];
    taken.extend(marks().filter_map(|mark| sign(at(mark.at), mark.point.kind)));
    let aircraft = shown.aircraft.map(|(place, _)| at(place));
    taken.extend(aircraft.map(|at| Rect::centred(at, AIRCRAFT, AIRCRAFT)));
    if let (PreviewOf::Airway { airway, .. }, Some(half)) = (&page.of, half(&shown.corners)) {
        let words = (airway.as_str(), Theme::WHITE);
        words_beside(canvas, &mut taken, at(half), words, map);
    }
    // The points of the ways that were not chosen have no names (fig. 6-20).
    for mark in marks().filter(|mark| !mark.is_aside) {
        plate(canvas, &mut taken, at(mark.at), mark, map);
    }
}

/// The room that the sign of a point takes. An altitude has none.
fn sign(at: Point, kind: RowKind) -> Option<Rect> {
    match kind {
        RowKind::Waypoint(kind) => Some(room(at, kind)),
        RowKind::Leg => None,
        _ => Some(Rect::centred(at, 2.0 * PLACE, 2.0 * PLACE)),
    }
}

/// The lines: over those of the ways that were not chosen the others, and over them that of the
/// leg being flown.
fn lines(
    canvas: &mut Canvas<'_>,
    corners: &[Option<PreviewCorner>],
    at: impl Fn([f32; 2]) -> Point,
) {
    let corners: Vec<PreviewCorner> = corners.iter().flatten().copied().collect();
    let lines = || corners.chunk_by(|_, next| !next.begins);
    let looks = [
        ((true, false), LEG, Theme::DISABLED),
        ((false, false), LEG, Theme::WHITE),
        ((false, true), ACTIVE, Theme::MAGENTA),
    ];
    for (which, wide, colour) in looks {
        let is_it = |line: &&[PreviewCorner]| {
            let any = |of: fn(&PreviewCorner) -> bool| line.iter().any(of);
            (any(|to| to.is_aside), any(|to| to.is_active)) == which
        };
        for line in lines().filter(is_it) {
            let points: Vec<Point> = line.iter().map(|corner| at(corner.at)).collect();
            canvas.path(&points, wide, colour);
        }
    }
}

/// The place half way along the lines.
fn half(corners: &[Option<PreviewCorner>]) -> Option<[f32; 2]> {
    let corners: Vec<PreviewCorner> = corners.iter().flatten().copied().collect();
    let ends = corners.iter().zip(corners.iter().skip(1));
    let pieces: Vec<_> = ends.filter(|(_, to)| !to.begins).collect();
    let long = |(from, to): &(&PreviewCorner, &PreviewCorner)| {
        let ([x, y], [to_x, to_y]) = (from.at, to.at);
        (to_x - x).hypot(to_y - y)
    };
    let mut left = pieces.iter().map(long).sum::<f32>() / 2.0;
    for piece in &pieces {
        let whole = long(piece);
        if left <= whole && whole > 0.0 {
            let ([x, y], [to_x, to_y]) = (piece.0.at, piece.1.at);
            let share = left / whole;
            return Some([x + share * (to_x - x), y + share * (to_y - y)]);
        }
        left -= whole;
    }
    None
}

/// The name of a point on a plate beside it.
fn plate(canvas: &mut Canvas<'_>, taken: &mut Vec<Rect>, at: Point, mark: &PreviewMark, map: Rect) {
    let words = (mark.point.ident.as_str(), colour(&mark.point));
    words_beside(canvas, taken, at, words, map);
}

/// `words` beside a place, at the first side of it that is free and on the map.
fn words_beside(
    canvas: &mut Canvas<'_>,
    taken: &mut Vec<Rect>,
    at: Point,
    (words, colour): (&str, sim_glass::Rgba8),
    map: Rect,
) {
    let is_active = colour == Theme::MAGENTA;
    let ink = if is_active { colour } else { Theme::BLACK };
    let style = bold(PageCaps::SMALL, ink);
    let wide = canvas.width(style, words) + 8.0;
    let aside = BESIDE + wide / 2.0;
    let above = BESIDE + PLATE / 2.0;
    let sides = [[-aside, 0.0], [aside, 0.0], [0.0, -above], [0.0, above]];
    let mut places = sides
        .into_iter()
        .map(|[x, y]| Rect::centred(pt(at.x + x, at.y + y), wide, PLATE));
    let is_free = |place: &Rect| {
        let is_inside = place.x >= map.x
            && place.right() <= map.right()
            && place.y >= map.y
            && place.bottom() <= map.bottom();
        is_inside && !taken.iter().any(|other| meets(*place, *other))
    };
    let Some(place) = places.find(is_free) else {
        return;
    };
    let ground = if is_active {
        Theme::BLACK
    } else {
        Theme::WHITE
    };
    canvas.rounded(place, 2.0, Some(ground), Some((1.0, colour)));
    leg_end(canvas, place.centre(), style, wide, words);
    taken.push(place);
}

fn meets(one: Rect, other: Rect) -> bool {
    one.x < other.right()
        && other.x < one.right()
        && one.y < other.bottom()
        && other.y < one.bottom()
}

/// The arrow to the north, and the room it takes.
fn north(canvas: &mut Canvas<'_>, map: Rect) -> Rect {
    let place = Rect::new(map.x + 5.0, map.y + 5.0, 26.0, 36.0);
    let (at, foot) = (place.centre(), place.bottom());
    let corners = [
        pt(at.x, place.y),
        pt(place.right(), foot),
        pt(at.x, foot - 8.0),
        pt(place.x, foot),
    ];
    canvas.edged_polygon(&corners, Theme::WHITE, 1.0, Theme::BLACK);
    canvas.text(
        pt(at.x, at.y + 3.0),
        bold(PageCaps::SMALL, Theme::BLACK),
        "N",
    );
    place
}

/// The scale with its length, and the room it takes.
fn length(canvas: &mut Canvas<'_>, map: Rect, scale: f32, shown: &PreviewMap) -> Rect {
    let place = Rect::new(map.right() - scale - 8.0, map.bottom() - 24.0, scale, 20.0);
    let foot = place.bottom() - 2.0;
    let ends = [
        pt(place.x, foot - 6.0),
        pt(place.x, foot),
        pt(place.right(), foot),
        pt(place.right(), foot - 6.0),
    ];
    canvas.path(&ends, 2.0, Theme::WHITE);
    let style = bold(PageCaps::SMALL, Theme::WHITE);
    let at = pt(place.centre().x, foot - 9.0);
    measured(canvas, at, style, 2.0 * scale, shown.range.as_str());
    place.inset(-3.0)
}

/// The aircraft from above, with its nose up.
fn aircraft(canvas: &mut Canvas<'_>) {
    let parts = [
        ([pt(0.0, -11.0), pt(0.0, 10.0)], 4.0),
        ([pt(-11.0, -1.0), pt(11.0, -1.0)], 4.0),
        ([pt(-5.0, 8.0), pt(5.0, 8.0)], 3.0),
    ];
    for (edge, colour) in [(2.0, Theme::BLACK), (0.0, Theme::WHITE)] {
        for ([from, to], wide) in parts {
            canvas.line(from, to, wide + edge, colour);
        }
    }
}
