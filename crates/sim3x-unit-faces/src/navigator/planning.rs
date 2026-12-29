//! What the pages have in common on which the crew plans (sec. 14.4 to 14.6), and how it chooses
//! the stretch for which it does.

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    AirView, PlanChoice, StretchList, StretchMode, StretchSide, StretchTouch, StretchView, Touch,
    UtilityTouch,
};

use super::entries::{ROWS, row, shown};
use super::keys::{Key, Look};
use super::measured::measured;
use super::signs::{arrow, from_to};
use crate::faces::bold;

/// A page in three columns and three rows (fig. 14-27 and 14-39).
pub(super) const GRID: Rect = Rect::new(76.0, 24.0, 396.0, 222.0);
pub(super) const GAP: f32 = 6.0;
/// How far a name and its value stand over and under the middle of their place.
const NAME: f32 = 16.0;
const VALUE: f32 = 12.0;
/// The keys for two places, the arrow between those, and how wide each key is.
const HERE: f32 = 84.0;
const END: f32 = 130.0;
/// What is worked out stands under the stretch, with the keys for the parts of the plan beside
/// that (fig. 14-36).
const BESIDE: f32 = 58.0;
/// What stands for a waypoint that is not known.
const NOWHERE: &str = "______";

const fn touch(touch: StretchTouch) -> Touch {
    Touch::Utility(UtilityTouch::Stretch(touch))
}

pub(super) fn cell(column: usize, row: usize) -> Rect {
    GRID.cell([3, 3], [column, row], GAP)
}

/// The upper row of the page.
const fn upper() -> Rect {
    Rect::new(GRID.x, GRID.y, GRID.w, (GRID.h - 2.0 * GAP) / 3.0)
}

/// The places of the keys for the ends of a stretch.
fn ends() -> [Rect; 2] {
    let upper = upper();
    let end = |left| Rect::new(left, upper.y, END, upper.h);
    [end(upper.x + HERE + GAP), end(upper.right() - END)]
}

pub(super) fn only_for_planning(canvas: &mut Canvas<'_>, place: Rect) {
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    for (line, words) in AirView::PLANNING.into_iter().enumerate() {
        let down = (line as f32 - 1.0) * PageCaps::ROW * 1.5;
        let at = pt(place.centre().x, place.centre().y + down);
        canvas.text_fitted(at, style, place.w, words);
    }
}

/// A value with its name over it.
pub(super) fn named(canvas: &mut Canvas<'_>, middle: Point, room: f32, name: &str, value: &str) {
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    canvas.text_fitted(pt(middle.x, middle.y - NAME), style, room, name);
    let style = bold(PageCaps::VALUE, Theme::WHITE);
    measured(canvas, pt(middle.x, middle.y + VALUE), style, room, value);
}

/// The keys for the stretch, and the one at `mode` that has it chosen from something else.
pub(super) fn keys(stretch: &StretchView, mode: Rect) -> Vec<Key> {
    let [chosen_from, plan, leg] = StretchView::NAMES;
    let look = Look::Value(chosen_from.to_owned(), stretch.mode.as_str().to_owned());
    let mut keys = vec![Key::new(mode, look, touch(StretchTouch::Mode))];
    match stretch.mode {
        StretchMode::Points => {
            let here = Rect::new(GRID.x, GRID.y, HERE, upper().h);
            let look = Look::Switch(StretchView::HERE.to_owned(), stretch.begins_here);
            keys.push(Key::new(here, look, touch(StretchTouch::Here)));
            let sides = StretchSide::ALL.into_iter().zip(ends()).zip(&stretch.names);
            keys.extend(
                sides
                    .filter(|((side, _), _)| *side == StretchSide::To || !stretch.begins_here)
                    .map(|((side, place), name)| {
                        let name = if name.is_empty() {
                            NOWHERE
                        } else {
                            name.as_str()
                        };
                        let look = Look::Value(side.as_str().to_owned(), name.to_owned());
                        Key::new(place, look, touch(StretchTouch::End(side)))
                    }),
            );
        }
        StretchMode::Plan => {
            let half = |nth| upper().cell([2, 1], [nth, 0], GAP);
            let [has_plans, has_legs] = stretch.has;
            let name = match &stretch.plan {
                Some(PlanChoice::Active(_)) => StretchView::ACTIVE,
                Some(PlanChoice::Stored(name)) => name.as_str(),
                None => NOWHERE,
            };
            let plan = Look::Value(plan.to_owned(), name.to_owned());
            keys.push(Key::new(half(0), plan, touch(StretchTouch::Plan)).working(has_plans));
            let leg = if stretch.plan.is_some() {
                Look::FromTo(leg, stretch.names, stretch.is_whole)
            } else {
                Look::Value(leg.to_owned(), NOWHERE.to_owned())
            };
            keys.push(Key::new(half(1), leg, touch(StretchTouch::Leg)).working(has_legs));
        }
    }
    keys
}

/// What stands between the keys for two places.
pub(super) fn draw(canvas: &mut Canvas<'_>, stretch: &StretchView) {
    if stretch.mode != StretchMode::Points {
        return;
    }
    let [from, to] = ends();
    let between = pt((from.right() + to.x) / 2.0, from.centre().y);
    arrow(canvas, between, Theme::WHITE);
    if stretch.begins_here {
        let style = bold(PageCaps::LABEL, Theme::WHITE);
        let name = StretchSide::From.as_str();
        let at = pt(from.centre().x, from.y + 14.0);
        canvas.text_fitted(at, style, from.w, name);
        here(canvas, stretch, pt(from.centre().x, from.y + 45.0), from.w);
    }
}

/// Where the aircraft is, in two lines round `middle`.
fn here(canvas: &mut Canvas<'_>, stretch: &StretchView, middle: Point, room: f32) {
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let lines = stretch
        .here
        .map_or([NOWHERE; 2].map(str::to_owned), |here| {
            here.map(|angle| angle.to_string())
        });
    for (line, down) in lines.iter().zip([-9.0, 9.0]) {
        canvas.text_fitted(pt(middle.x, middle.y + down), style, room, line);
    }
}

/// The keys for the parts of the plan before and behind the one of which something is worked out.
pub(super) fn keys_beside(stretch: &StretchView) -> Vec<Key> {
    if stretch.mode == StretchMode::Points {
        return Vec::new();
    }
    let upper = upper();
    let place = |left| Rect::new(left, upper.y + 4.0, BESIDE, upper.h - 14.0);
    let places = [place(upper.x + 4.0), place(upper.right() - BESIDE - 4.0)];
    let touches = [StretchTouch::Before, StretchTouch::Behind];
    let keys = places.into_iter().zip(StretchView::BESIDE).zip(touches);
    keys.zip(stretch.leads)
        .map(|(((place, word), does), leads)| Key::words(place, word, touch(does)).working(leads))
        .collect()
}

/// The stretch over what is worked out of it.
pub(super) fn heading(canvas: &mut Canvas<'_>, stretch: &StretchView) {
    let upper = upper();
    let style = bold(PageCaps::VALUE, Theme::WHITE);
    let room = Rect::new(
        upper.x + BESIDE + 12.0,
        upper.y,
        upper.w - 2.0 * (BESIDE + 12.0),
        upper.h - 6.0,
    );
    let [from, to] = stretch.names.each_ref().map(|name| {
        if name.is_empty() {
            NOWHERE
        } else {
            name.as_str()
        }
    });
    if stretch.begins_here && stretch.mode == StretchMode::Points {
        let (left, right) = room.split_left(room.w / 2.0);
        here(canvas, stretch, left.centre(), left.w);
        from_to(canvas, right, style, ["", to], "");
        return;
    }
    if stretch.is_whole {
        // It stands over the arrow (fig. 14-25).
        let style = bold(PageCaps::LABEL, Theme::WHITE);
        canvas.text(
            pt(room.centre().x, room.y + 10.0),
            style,
            StretchView::WHOLE,
        );
    }
    from_to(canvas, room, style, [from, to], "");
}

/// The rows from which a plan or a part of it is chosen (fig. 14-23, 14-24, 14-34 and 14-35).
pub(super) fn keys_of_list(list: &StretchList) -> Vec<Key> {
    match list {
        StretchList::Plans(lines) => {
            let rows = shown(lines).map(|(nth, line)| {
                let words = match line.plan {
                    PlanChoice::Active([from, to]) => {
                        let [from, to] = [&from, &to].map(|name| name.as_str());
                        format!("{from} / {to} {}", StretchList::ACTIVE)
                    }
                    PlanChoice::Stored(name) => name.as_str().to_owned(),
                };
                let place = row(ROWS, lines.len(), nth);
                let look = Look::Words(words, line.is_chosen);
                Key::new(place, look, touch(StretchTouch::Line(nth)))
            });
            rows.collect()
        }
        StretchList::Legs(lines) => {
            let rows = shown(lines).map(|(nth, line)| {
                let look = Look::FromToRow(line.names, line.is_whole, line.is_chosen);
                let place = row(ROWS, lines.len(), nth);
                Key::new(place, look, touch(StretchTouch::Line(nth)))
            });
            rows.collect()
        }
    }
}
