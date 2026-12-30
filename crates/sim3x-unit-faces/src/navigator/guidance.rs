//! The page with the guidance along the flight plan (sec. 1.11, 8.4 and 8.5).

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{
    BeginView, EndView, Field, FieldView, GuidanceShown, GuidanceTouch, GuidanceView, HoldShown,
    LegBegin, LegView, NeedleView, ToFrom, Touch,
};

use super::entries::frame;
use super::keys::{Key, Look};
use super::measured::{leg_end, measured};
use super::pads;
use super::settings::title;
use super::signs::{FIX_DISC, arrow, direct, fix_disc};
use super::writing::{Writing, angle, course, in_lines};
use crate::faces::bold;

/// The six values, row by row, and how far under the top of its cell a name and a value stand.
const FIELDS: Rect = Rect::new(77.0, 30.0, 392.0, 108.0);
const NAME: f32 = 10.0;
const VALUE: f32 = 35.0;
/// The same as keys.
const FIELD_KEYS: Rect = Rect::new(77.0, 34.0, 392.0, 152.0);
/// The leg that is flown, and where its points and the arrows between them stand.
const LEG: Rect = Rect::new(75.0, 141.0, 396.0, 29.0);
const POINTS: [f32; 3] = [133.0, 271.0, 411.0];
const ARROWS: [f32; 2] = [207.0, 349.0];
/// The keys at both sides of the course indicator.
const SOURCE: Rect = Rect::new(81.0, 177.0, 69.0, 66.0);
const HOLD: Rect = Rect::new(397.0, 177.0, 69.0, 66.0);
/// The scale, and how far apart its dots are, of which the last ones are full scale.
const SCALE: Rect = Rect::new(156.0, 194.0, 230.0, 30.0);
const DOT: f32 = 52.5;
/// The keys of the menu.
const MENU: Rect = Rect::new(120.0, 80.0, 308.0, 76.0);

const fn touch(touch: GuidanceTouch) -> Touch {
    Touch::Guidance(touch)
}

fn cell(nth: usize) -> Rect {
    FIELDS.cell([3, 2], [nth % 3, nth / 3], 6.0)
}

pub(super) fn keys(page: &GuidanceView, writing: &Writing) -> Vec<Key> {
    match page {
        GuidanceView::Shown(page) => of_page(page),
        GuidanceView::Menu => [
            (GuidanceView::CONFIGURE, GuidanceTouch::Configure),
            (GuidanceView::RESTORE, GuidanceTouch::Restore),
        ]
        .into_iter()
        .enumerate()
        .map(|(nth, (words, does))| {
            Key::words(
                MENU.cell([2, 1], [nth, 0], 16.0),
                in_lines(words),
                touch(does),
            )
        })
        .collect(),
        GuidanceView::Fields(fields) => fields
            .iter()
            .enumerate()
            .map(|(nth, shown)| {
                let place = FIELD_KEYS.cell([3, 2], [nth % 3, nth / 3], 8.0);
                let name = shown.field.as_str().to_owned();
                let look = Look::Value(name, writing.field(shown));
                Key::new(place, look, touch(GuidanceTouch::Field(nth)))
            })
            .collect(),
        GuidanceView::Course(_) => pads::digits(),
    }
}

fn of_page(page: &GuidanceShown) -> Vec<Key> {
    let mut keys = vec![Key::new(LEG, Look::Bare, touch(GuidanceTouch::Leg))];
    // What is no value is a key here as well.
    for (nth, shown) in page.fields.iter().enumerate() {
        if let Some(FieldView { field, .. }) = shown
            && !matches!(field, Field::Data(_))
        {
            let words = in_lines(field.as_str());
            keys.push(Key::words(
                cell(nth),
                words,
                touch(GuidanceTouch::Field(nth)),
            ));
        }
    }
    if let Some(works) = page.source_key {
        keys.push(Key::words(SOURCE, "CDI", touch(GuidanceTouch::Source)).working(works));
    }
    let (word, works) = page.hold_key;
    keys.push(Key::words(HOLD, word, touch(GuidanceTouch::Hold)).working(works));
    keys
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &GuidanceView, writing: &Writing) {
    match page {
        GuidanceView::Shown(page) => {
            title(canvas, GuidanceView::TITLE);
            for (nth, shown) in page.fields.iter().enumerate() {
                if let Some(shown) = shown
                    && matches!(shown.field, Field::Data(_))
                {
                    value(canvas, cell(nth), shown, writing);
                }
            }
            frame(canvas, LEG);
            if let Some(leg) = &page.leg {
                points(canvas, leg);
            }
            if let Some(hold) = page.hold {
                hold_status(canvas, pt(271.0, 182.0), hold);
            }
            indicator(canvas, page.needle.as_ref());
        }
        GuidanceView::Menu => title(canvas, GuidanceView::MENU),
        GuidanceView::Fields(_) => title(canvas, GuidanceView::TITLE),
        GuidanceView::Course(entry) => pads::course(canvas, GuidanceView::COURSE, entry),
    }
}

fn value(canvas: &mut Canvas<'_>, place: Rect, shown: &FieldView, writing: &Writing) {
    let x = place.centre().x;
    let name = bold(PageCaps::LABEL, Theme::LABEL);
    canvas.text_fitted(pt(x, place.y + NAME), name, place.w, shown.field.as_str());
    let value = bold(PageCaps::DIALLED, Theme::WHITE);
    let at = pt(x, place.y + VALUE);
    measured(canvas, at, value, place.w - 4.0, &writing.field(shown));
}

/// The point that is flown to is magenta, and so is what leads there.
fn points(canvas: &mut Canvas<'_>, leg: &LegView) {
    let y = LEG.centre().y;
    let [from, to, next] = POINTS.map(|x| pt(x, y));
    let [first, second] = ARROWS.map(|x| pt(x, y));
    let white = bold(PageCaps::VALUE, Theme::WHITE);
    let magenta = bold(PageCaps::VALUE, Theme::MAGENTA);
    match &leg.begin {
        BeginView::Held(course) => {
            let words = format!("{} {}", BeginView::HELD, angle(*course));
            canvas.text_fitted(from, magenta, 102.0, &words);
        }
        BeginView::Flown(flown) => canvas.text_fitted(from, magenta, 102.0, &course(flown)),
        BeginView::Leg(LegBegin::At(ident)) => {
            canvas.text_fitted(from, white, 110.0, ident.as_str());
        }
        BeginView::Leg(LegBegin::Direct) => direct(canvas, from, Theme::MAGENTA),
        BeginView::Leg(LegBegin::Nowhere) => {}
    }
    if !matches!(leg.begin, BeginView::Leg(LegBegin::Direct)) {
        arrow(canvas, first, Theme::MAGENTA);
    }
    point(canvas, to, &leg.to, (110.0, Theme::MAGENTA));
    if let Some(leg) = &leg.next {
        arrow(canvas, second, Theme::WHITE);
        point(canvas, next, leg, (100.0, Theme::WHITE));
    }
}

/// What a leg leads to, in the middle of `room` round `centre`, with the disc that tells what a
/// point is for in the approach (fig. 8-48).
fn point(canvas: &mut Canvas<'_>, centre: Point, shown: &EndView, (room, colour): (f32, Rgba8)) {
    let style = bold(PageCaps::VALUE, colour);
    let (ident, fix) = match shown {
        EndView::At(ident, Some(fix)) => (ident.as_str(), *fix),
        EndView::At(ident, None) => {
            return leg_end(canvas, centre, style, room, ident.as_str());
        }
        EndView::Turn(flown) => return canvas.text_fitted(centre, style, room, &course(flown)),
    };
    let disc = 2.0 * FIX_DISC + 1.0;
    let room = room - disc;
    let wide = canvas.width(style, ident).min(room);
    canvas.text_fitted(pt(centre.x - disc / 2.0, centre.y), style, room, ident);
    let at = pt(centre.x + (wide + 1.0) / 2.0, centre.y);
    fix_disc(canvas, at, fix, colour);
}

/// Formats and draws the active hold outbound timer or distance (sec. 6.7).
pub(super) fn hold_text(hold: HoldShown) -> (String, Rgba8) {
    match hold {
        HoldShown::Time {
            elapsed_s,
            is_outbound,
        } => {
            let total = elapsed_s.max(0.0).floor() as u32;
            let words = format!("HLD {}:{:02}", total / 60, total % 60);
            let colour = if is_outbound {
                Theme::MAGENTA
            } else {
                Theme::WHITE
            };
            (words, colour)
        }
        HoldShown::Distance { flown, is_outbound } => {
            let words = format!("HLD {:.1} NM", flown.get());
            let colour = if is_outbound {
                Theme::MAGENTA
            } else {
                Theme::WHITE
            };
            (words, colour)
        }
    }
}

fn hold_status(canvas: &mut Canvas<'_>, at: Point, hold: HoldShown) {
    let (words, colour) = hold_text(hold);
    let style = bold(PageCaps::SMALL, colour);
    canvas.text(at, style, &words);
}

/// The scale with the needle and the flag that tells to or from (sec. 6). Without guidance
/// neither of them is there.
fn indicator(canvas: &mut Canvas<'_>, needle: Option<&NeedleView>) {
    frame(canvas, SCALE);
    let middle = SCALE.centre();
    for nth in [-2.0, -1.0, 1.0, 2.0] {
        canvas.ring(pt(middle.x + DOT * nth, middle.y), 3.5, 1.5, Theme::WHITE);
    }
    let Some(needle) = needle else {
        return;
    };
    if let Some(to_from) = needle.to_from {
        let way = match to_from {
            ToFrom::To => 1.0,
            ToFrom::From => -1.0,
        };
        let foot = middle.y + 10.0 * way;
        let flag = [
            pt(middle.x, middle.y - 10.0 * way),
            pt(middle.x + 10.0, foot),
            pt(middle.x - 10.0, foot),
        ];
        canvas.polygon(&flag, Theme::WHITE);
    }
    if let Some(right) = needle.right {
        // Beyond full scale it stands at the last dot.
        let x = middle.x + 2.0 * DOT * right.clamp(-1.0, 1.0) as f32;
        let ends = [pt(x, SCALE.y + 2.0), pt(x, SCALE.bottom() - 2.0)];
        canvas.path(&ends, 5.0, Theme::MAGENTA);
    }
}
