//! The picture of a way before it is flown (fig. 4-26 and 4-70). The map has no ground: nobody
//! tells the unit what lies there.

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    PreviewCorner, PreviewLine, PreviewMap, PreviewMark, PreviewOf, PreviewRow, PreviewView,
    RowKind,
};

use super::entries::shown;
use super::measured::{leg_end, measured};
use super::signs::symbol;
use super::slider::Window;
use super::writing::course;
use crate::faces::bold;

/// The list and the map of the plan, and those of an airway.
pub(crate) const PLAN: [Rect; 2] = [
    Rect::new(74.0, 29.0, 168.0, 220.8),
    Rect::new(248.0, 29.0, 230.0, 220.8),
];
pub(crate) const AIRWAY: [Rect; 2] = [
    Rect::new(74.0, 29.0, 124.0, 220.8),
    Rect::new(202.0, 29.0, 276.0, 220.8),
];
/// How much of the list of an airway stands over its rows.
const SEQUENCE: f32 = 20.0;
/// Where the title stands.
const TITLE: f32 = 14.0;
/// How wide the line of a leg is, and that of the one being flown.
const LEG: f32 = 2.0;
const ACTIVE: f32 = 3.5;
/// The words at a point, from it: beside its symbol.
const BESIDE: f32 = 11.0;
const PLATE: f32 = 17.0;

/// The list and the map.
const fn parts(of: &PreviewOf) -> [Rect; 2] {
    match of {
        PreviewOf::Plan | PreviewOf::Stored(_) => PLAN,
        PreviewOf::Airway { .. } => AIRWAY,
    }
}

/// The window of the list, whose slider stands between it and the map. No figure has a list that is
/// too long for it: that is assumed.
pub(super) fn window(page: &PreviewView) -> Window {
    let [list, _] = parts(&page.of);
    let mut rows = list.inset(3.0);
    if let PreviewOf::Airway { .. } = page.of {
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
    rows(canvas, page, list);
    canvas.fill(map, Theme::BLACK);
    if let Some(shown) = &page.map {
        canvas.clipped(map, |canvas| chart(canvas, page, shown, map));
    }
    canvas.rounded(map, 0.0, None, Some((1.0, Theme::RULE)));
}

fn rows(canvas: &mut Canvas<'_>, page: &PreviewView, list: Rect) {
    canvas.rounded(list, 5.0, Some(Theme::BLACK), Some((1.5, Theme::EDGE)));
    if let PreviewOf::Airway { .. } = page.of {
        let (head, _) = list.inset(3.0).split_top(SEQUENCE);
        let style = bold(PageCaps::LABEL, Theme::WHITE);
        canvas.text_fitted(head.centre(), style, head.w, PreviewView::SEQUENCE);
    }
    for (nth, PreviewLine { row, course: flown }) in shown(&page.lines) {
        let rows = window(page).rows;
        let place = rows.cell([1, page.of.rows_in_view()], [0, nth], 0.0);
        let (at, room) = (pt(place.x + 5.0, place.centre().y), place.w - 34.0);
        if let Some(flown) = &flown {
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
            continue;
        }
        let style = bold(PageCaps::ROW, colour(&row)).left();
        leg_end(canvas, at, style, room, row.ident.as_str());
        if let RowKind::Waypoint(kind) = row.kind {
            symbol(canvas, pt(place.right() - 14.0, at.y), kind);
        }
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
        if let RowKind::Waypoint(kind) = mark.point.kind {
            symbol(canvas, at(mark.at), kind);
        } else {
            canvas.disc(at(mark.at), 3.0, Theme::FOCUS);
        }
    }
    if let Some((place, track)) = shown.aircraft {
        let turned = track.map_or(0.0, |track| track.get().to_radians()) as f32;
        canvas.placed(at(place), turned, aircraft);
    }
    // The words of a point are left out where those of another stand already.
    let mut taken = vec![north(canvas, map), length(canvas, map, scale, shown)];
    if let (PreviewOf::Airway { airway, .. }, Some(half)) = (&page.of, half(&shown.corners)) {
        let words = (airway.as_str(), Theme::WHITE);
        words_beside(canvas, &mut taken, at(half), words, map);
    }
    for mark in marks() {
        plate(canvas, &mut taken, at(mark.at), mark, map);
    }
}

/// The lines, and that of the leg being flown over the others.
fn lines(
    canvas: &mut Canvas<'_>,
    corners: &[Option<PreviewCorner>],
    at: impl Fn([f32; 2]) -> Point,
) {
    let corners: Vec<PreviewCorner> = corners.iter().flatten().copied().collect();
    let lines = || corners.chunk_by(|_, next| !next.begins);
    for is_active in [false, true] {
        let (wide, colour) = if is_active {
            (ACTIVE, Theme::MAGENTA)
        } else {
            (LEG, Theme::WHITE)
        };
        for line in lines().filter(|line| line.iter().any(|to| to.is_active) == is_active) {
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
    canvas.text(place.centre(), style, words);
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
