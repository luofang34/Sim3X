//! The pages with the flight plan (sec. 1.12, 4.1 to 4.3 and 5.6).

use sim_glass::{Align, ButtonLook, Canvas, PageCaps, Point, Rect, Rgba8, Text, Theme, Ui, pt};
use sim3x_navigator::{
    IdentView, LegMark, Place, PlanKey, PlanLine, PlanListView, PlanMenuView, PlanPageView,
    PlanTouch, PlanValue, PointLine, QuestionView, RowKind, SeveralView, Touch, WaypointKey,
    WaypointKind, WaypointView,
};

use super::entries::{EDGE, ROWS, TITLE, frame, row, shown, title};
use super::keys::Key;
use super::pads;
use super::writing::{Writing, angle, in_lines};
use crate::faces::bold;

/// The end of the title, where the columns have their names.
const COLUMNS: Point = pt(464.0, 14.0);
/// Where the mark of the leg that is flown runs, beside the keys of the points.
const LEG: f32 = 86.0;
/// The key of a point, and the figures beside it.
const POINT: [f32; 2] = [98.0, 230.0];
const VALUES: [f32; 2] = [334.0, 126.0];
/// The options of a waypoint and the keys of the menu, in three rows.
const OPTIONS: Rect = Rect::new(76.0, 28.0, 396.0, 218.0);
/// What stands on the page while something is asked, and its key.
const QUESTION: Rect = Rect::new(120.0, 30.0, 310.0, 190.0);
const ACCEPT: Rect = Rect::new(215.0, 144.0, 120.0, 60.0);
/// The field for an identifier, what stands under it, and the two keys at its right.
const IDENT: Rect = Rect::new(76.0, 14.0, 164.0, 30.0);
const NAMED: Point = pt(78.0, 59.0);
const ERASE: Rect = Rect::new(246.0, 14.0, 60.0, 54.0);
const PREDICTED: Rect = Rect::new(312.0, 2.0, 160.0, 72.0);

pub(super) fn keys(page: &PlanPageView) -> Vec<Key> {
    match page {
        PlanPageView::List(page) => of_list(page),
        PlanPageView::Options(page) => of_options(page),
        PlanPageView::Menu(page) => of_menu(page),
        PlanPageView::Asks(_) => {
            vec![Key::words(ACCEPT, "OK", Touch::Plan(PlanTouch::Accept))]
        }
        PlanPageView::Ident(page) => of_identifier(page),
        PlanPageView::Several(page) => {
            let lines = shown(&page.lines);
            let key = |(nth, _)| bare(line(nth), PlanTouch::Found(nth));
            lines.map(key).collect()
        }
    }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &PlanPageView, writing: &Writing) {
    match page {
        PlanPageView::List(page) => list(canvas, page, writing),
        PlanPageView::Options(page) => {
            let ident = page.point.ident;
            heading(canvas, &format!("{} - {}", ident.as_str(), page.title()));
        }
        PlanPageView::Menu(_) => heading(canvas, PlanMenuView::TITLE),
        PlanPageView::Asks(page) => question(canvas, page),
        PlanPageView::Ident(page) => identifier(canvas, page),
        PlanPageView::Several(page) => several(canvas, page, writing),
    }
}

/// A key that is drawn with what stands on it.
fn bare(place: Rect, touch: PlanTouch) -> Key {
    Key::new(place, super::keys::Look::Bare, Touch::Plan(touch))
}

/// The body of such a key.
fn body(canvas: &mut Canvas<'_>, place: Rect) {
    // A finger goes by the table of keys.
    let mut hits = Vec::new();
    Ui::<Touch>::new(canvas, &mut hits, None).button_body(place, ButtonLook::default());
}

fn heading(canvas: &mut Canvas<'_>, words: &str) {
    let at = pt(OPTIONS.centre().x, TITLE.y);
    canvas.text_fitted(at, bold(PageCaps::ROW, Theme::WHITE), 380.0, words);
}

fn line(nth: usize) -> Rect {
    row(ROWS, 3, nth)
}

fn point(nth: usize) -> Rect {
    let [x, wide] = POINT;
    let Rect { y, h, .. } = line(nth);
    Rect::new(x, y, wide, h).inset(2.0)
}

fn of_list(page: &PlanListView) -> Vec<Key> {
    let lines = shown(&page.lines);
    let key = |(nth, shown): (usize, PlanLine)| match shown {
        PlanLine::Point(_) => bare(point(nth), PlanTouch::Point(nth)),
        PlanLine::Add => {
            let Rect { x, y, w, .. } = line(nth);
            // The figure has it lower than the points.
            let place = Rect::new(x, y, w, 50.0);
            Key::words(place, PlanLine::ADD, Touch::Plan(PlanTouch::Add))
        }
    };
    lines.map(key).collect()
}

fn list(canvas: &mut Canvas<'_>, page: &PlanListView, writing: &Writing) {
    let style = bold(PageCaps::ROW, Theme::WHITE);
    if let Some(ident) = page.direct {
        direct(canvas, pt(TITLE.x + 8.0, TITLE.y));
        let at = pt(TITLE.x + 28.0, TITLE.y);
        canvas.text_fitted(at, style.left(), 200.0, ident.as_str());
    } else {
        let end = |ident: &str| if ident.is_empty() { "______" } else { ident }.to_owned();
        let [from, to] = page.ends.map(|ident| end(ident.as_str()));
        canvas.text_fitted(TITLE, style.left(), 240.0, &format!("{from} / {to}"));
    }
    let [first, second] = page.columns.map(|column| column.as_str());
    let small = bold(PageCaps::SMALL, Theme::LABEL).right();
    canvas.text(COLUMNS, small, &format!("{first} / {second}"));
    for (nth, shown) in shown(&page.lines) {
        if let PlanLine::Point(shown) = shown {
            frame(canvas, line(nth));
            of_plan(canvas, nth, &shown, writing);
        }
    }
    leg(canvas, page);
}

/// A point of the plan with its figures. The one to which the aircraft flies is magenta.
fn of_plan(canvas: &mut Canvas<'_>, nth: usize, shown: &PointLine, writing: &Writing) {
    let is_next = matches!(shown.leg, Some(LegMark::To | LegMark::Direct));
    let of = |colour| if is_next { Theme::MAGENTA } else { colour };
    let place = point(nth);
    body(canvas, place);
    let kind = match shown.kind {
        RowKind::Waypoint(kind) => Some(kind),
        RowKind::Hold | RowKind::Leg => None,
    };
    let colours = [of(Theme::CYAN), Theme::WHITE];
    waypoint(
        canvas,
        place,
        [shown.ident.as_str(), shown.name.as_str()],
        kind,
        colours,
    );
    if shown.is_beside {
        let at = pt(place.right() - 28.0, place.y + 20.0);
        let style = bold(PageCaps::LABEL, Theme::MAGENTA).right();
        canvas.text(at, style, "-P");
    }
    let [x, wide] = VALUES;
    let style = bold(PageCaps::TITLE, of(Theme::WHITE)).right();
    for (value, y) in shown.values.iter().zip([place.y + 19.0, place.y + 48.0]) {
        let written = match value {
            PlanValue::Angle(value) => angle(*value),
            PlanValue::Distance(value) => writing.distance_or_dashes(*value),
        };
        canvas.text_fitted(pt(x + wide, y), style, wide - 6.0, &written);
    }
}

/// An identifier and a name in `place`, with the symbol of what it is.
fn waypoint(
    canvas: &mut Canvas<'_>,
    place: Rect,
    [ident, name]: [&str; 2],
    kind: Option<WaypointKind>,
    [upper, lower]: [Rgba8; 2],
) {
    let left = place.x + 10.0;
    let large = bold(PageCaps::VALUE, upper).left();
    let at = pt(left, place.y + place.h * 0.32);
    canvas.text_fitted(at, large, place.w - 62.0, ident);
    let small = bold(PageCaps::LABEL, lower).left();
    let below = pt(left, place.y + place.h * 0.74);
    canvas.text_fitted(below, small, place.w - 18.0, name);
    if let Some(kind) = kind {
        symbol(canvas, pt(place.right() - 15.0, at.y), kind);
    }
}

/// The symbol of a waypoint, simpler than those of the figures: what kind of airport it is they
/// tell as well, and here nobody does (table 8-19).
fn symbol(canvas: &mut Canvas<'_>, at: Point, kind: WaypointKind) {
    const HALF: f32 = 7.0;
    let corners = |count: usize, from_deg: f32| -> Vec<Point> {
        let step = 360.0 / count as f32;
        let corner = |nth: usize| (from_deg + step * nth as f32).to_radians();
        let corners = (0..count).map(|nth| sim_glass::polar(at, HALF, corner(nth)));
        corners.collect()
    };
    match kind {
        WaypointKind::Airport => {
            canvas.disc(at, HALF - 1.0, Theme::FOCUS);
            for way in [[0.0, 1.0], [1.0, 0.0]] {
                let [x, y] = way.map(|share: f32| share * (HALF + 1.5));
                canvas.line(
                    pt(at.x - x, at.y - y),
                    pt(at.x + x, at.y + y),
                    2.0,
                    Theme::FOCUS,
                );
            }
            canvas.line(
                pt(at.x, at.y - 4.0),
                pt(at.x, at.y + 4.0),
                2.0,
                Theme::BLACK,
            );
        }
        WaypointKind::Intersection => canvas.polygon(&corners(3, 0.0), Theme::FOCUS),
        WaypointKind::Vor => {
            canvas.outline(&corners(6, 90.0), 2.0, Theme::FOCUS);
            canvas.disc(at, 1.5, Theme::FOCUS);
        }
        WaypointKind::Ndb => {
            canvas.ring(at, HALF - 1.0, 2.5, Theme::MAGENTA);
            canvas.disc(at, 1.5, Theme::MAGENTA);
        }
        WaypointKind::Visual => canvas.polygon(&corners(4, 0.0), Theme::MAGENTA),
        WaypointKind::User => canvas.outline(&corners(4, 45.0), 2.0, Theme::FOCUS),
    }
}

/// The sign of a direct course: a letter with an arrow through it.
fn direct(canvas: &mut Canvas<'_>, at: Point) {
    canvas.text(at, bold(PageCaps::TITLE, Theme::MAGENTA), "D");
    canvas.line(
        pt(at.x - 9.0, at.y),
        pt(at.x + 11.0, at.y),
        1.5,
        Theme::MAGENTA,
    );
    head(canvas, pt(at.x + 15.0, at.y));
}

/// The head of an arrow to the right that ends at `tip`.
fn head(canvas: &mut Canvas<'_>, tip: Point) {
    let corners = [
        tip,
        pt(tip.x - 7.0, tip.y - 5.0),
        pt(tip.x - 7.0, tip.y + 5.0),
    ];
    canvas.polygon(&corners, Theme::MAGENTA);
}

/// The leg that is flown, from the point where it begins to the one where it ends. The list
/// may have been moved so that only one of them is in view.
fn leg(canvas: &mut Canvas<'_>, page: &PlanListView) {
    const WIDE: f32 = 2.5;
    let marked = |wanted: LegMark| {
        let mut lines = shown(&page.lines);
        let of = |line: PlanLine| match line {
            PlanLine::Point(line) => line.leg,
            PlanLine::Add => None,
        };
        lines
            .find(|(_, line)| of(*line) == Some(wanted))
            .map(|(nth, _)| line(nth).centre().y)
    };
    let right = POINT[0];
    if let Some(y) = marked(LegMark::Direct) {
        canvas.line(pt(LEG - 4.0, y), pt(right - 6.0, y), WIDE, Theme::MAGENTA);
        return head(canvas, pt(right, y));
    }
    let [from, to] = [marked(LegMark::From), marked(LegMark::To)];
    if from.is_none() && to.is_none() {
        return;
    }
    let top = from.unwrap_or(ROWS.y);
    let foot = to.unwrap_or(ROWS.bottom());
    canvas.line(pt(LEG, top), pt(LEG, foot), WIDE, Theme::MAGENTA);
    if from.is_some() {
        canvas.line(pt(LEG, top), pt(right, top), WIDE, Theme::MAGENTA);
    }
    if to.is_some() {
        canvas.line(pt(LEG, foot), pt(right - 6.0, foot), WIDE, Theme::MAGENTA);
        head(canvas, pt(right, foot));
    }
}

/// The keys stand as in fig. 4-8: the narrow ones in the halves of a half.
fn of_options(page: &WaypointView) -> Vec<Key> {
    let keys = page.keys.iter().flatten();
    let key = |(key, works): &(WaypointKey, bool)| {
        let quarter = |column, row| OPTIONS.cell([4, 3], [column, row], 6.0);
        let half = |column, row| OPTIONS.cell([2, 3], [column, row], 6.0);
        let place = match key {
            WaypointKey::Activate => half(0, 0),
            WaypointKey::LoadProcedure | WaypointKey::LoadAirway => half(1, 0),
            WaypointKey::InsertBefore => quarter(0, 1),
            WaypointKey::InsertAfter => quarter(1, 1),
            WaypointKey::Info => half(1, 1),
            WaypointKey::AlongTrack => quarter(0, 2),
            WaypointKey::Hold => quarter(1, 2),
            WaypointKey::Remove => half(1, 2),
        };
        let touch = Touch::Plan(PlanTouch::Waypoint(*key));
        let is_narrow = place.w < OPTIONS.w / 3.0;
        let words = if is_narrow {
            in_lines(key.as_str())
        } else {
            key.as_str().to_owned()
        };
        Key::words(place, words, touch).working(*works)
    };
    keys.map(key).collect()
}

/// The keys stand as in fig. 4-3.
fn of_menu(page: &PlanMenuView) -> Vec<Key> {
    let key = |(key, works): &(PlanKey, bool)| {
        let place = |column, row| OPTIONS.cell([3, 3], [column, row], 6.0);
        let place = match key {
            PlanKey::Catalog => place(0, 0),
            PlanKey::Store => place(1, 0),
            PlanKey::Delete => place(2, 0),
            PlanKey::Preview => place(0, 1),
            PlanKey::ParallelTrack => place(1, 1),
            PlanKey::Invert => place(2, 1),
            PlanKey::DataFields => {
                let [left, right] = [place(1, 2), place(2, 2)];
                Rect::centred(
                    pt((left.right() + right.x) / 2.0, left.centre().y),
                    left.w,
                    left.h,
                )
            }
        };
        let touch = Touch::Plan(PlanTouch::Key(*key));
        Key::words(place, in_lines(key.as_str()), touch).working(*works)
    };
    page.keys.iter().map(key).collect()
}

fn question(canvas: &mut Canvas<'_>, page: &QuestionView) {
    let edge = Some((2.0, Theme::EDGE));
    canvas.rounded(QUESTION, 6.0, Some(Theme::WINDOW), edge);
    let middle = QUESTION.centre().x;
    let style = bold(PageCaps::TITLE, Theme::WHITE);
    canvas.text_fitted(
        pt(middle, QUESTION.y + 24.0),
        style,
        QUESTION.w - 20.0,
        page.words(),
    );
    let Some(point) = page.point() else {
        return;
    };
    let at = pt(middle, QUESTION.y + 70.0);
    let sim3x_navigator::PlanQuestion::Activate(_) = page.question else {
        return canvas.text(at, style, point.ident.as_str());
    };
    let from = page
        .from
        .map_or(String::new(), |from| from.as_str().to_owned());
    canvas.text(pt(at.x - 24.0, at.y), style.right(), &from);
    canvas.line(
        pt(at.x - 14.0, at.y),
        pt(at.x + 6.0, at.y),
        2.0,
        Theme::MAGENTA,
    );
    head(canvas, pt(at.x + 13.0, at.y));
    canvas.text(pt(at.x + 24.0, at.y), style.left(), point.ident.as_str());
}

fn of_identifier(page: &IdentView) -> Vec<Key> {
    let mut keys = pads::of_identifier(&page.keys);
    keys.push(Key::words(ERASE, "BKSP", Touch::Erase));
    if page.predicted.is_some() {
        keys.push(bare(PREDICTED, PlanTouch::Predicted));
    }
    keys
}

/// The field stands with what was entered, and dimmed what completes it (fig. 1-26 to 1-28).
fn identifier(canvas: &mut Canvas<'_>, page: &IdentView) {
    canvas.fill(IDENT, Theme::RULE);
    let entered = page.entry.text();
    let entered = entered.as_str();
    let found = page.found.as_ref().map(|place| place.waypoint);
    let whole = found
        .as_ref()
        .map_or("", |waypoint| waypoint.ident.as_str());
    let rest = whole.strip_prefix(entered).unwrap_or_default();
    let count = entered.chars().count() + rest.chars().count();
    let empty = "_".repeat(sim3x_navigator::IDENT_PLACES.saturating_sub(count));
    let style = |colour| bold(PageCaps::VALUE, colour);
    let runs: [(Text, &str); 3] = [
        (style(Theme::CYAN), entered),
        (style(Theme::DISABLED), rest),
        (style(Theme::CYAN), &empty),
    ];
    canvas.runs(pt(IDENT.x + 8.0, IDENT.centre().y), Align::Left, &runs);
    if let Some(waypoint) = found {
        symbol(
            canvas,
            pt(IDENT.right() - 14.0, IDENT.centre().y),
            waypoint.kind,
        );
    }
    let name = page.found.as_ref().map(|place| place.name);
    let below = match &name {
        _ if page.has_several => IdentView::SEVERAL,
        Some(name) => name.as_str(),
        None if entered.is_empty() => "",
        None => IdentView::NONE,
    };
    let label = bold(PageCaps::LABEL, Theme::WHITE).left();
    canvas.text_fitted(NAMED, label, IDENT.w, below);
    if let Some(place) = page.predicted {
        predicted(canvas, &place);
    }
    pads::slider(canvas, &page.keys, false);
}

fn predicted(canvas: &mut Canvas<'_>, place: &Place) {
    let edge = Some((EDGE, Theme::RULE));
    canvas.rounded(PREDICTED, 5.0, Some(Theme::BENEATH), edge);
    let at = pt(PREDICTED.centre().x, PREDICTED.y + 10.0);
    canvas.text(
        at,
        bold(PageCaps::SMALL, Theme::LABEL),
        IdentView::PREDICTED,
    );
    let (_, key) = PREDICTED.inset(3.0).split_top(16.0);
    body(canvas, key);
    let words = [place.waypoint.ident.as_str(), place.name.as_str()];
    let kind = Some(place.waypoint.kind);
    waypoint(canvas, key, words, kind, [Theme::WHITE; 2]);
}

fn several(canvas: &mut Canvas<'_>, page: &SeveralView, writing: &Writing) {
    title(
        canvas,
        &format!("{}: {}", SeveralView::TITLE, page.ident.as_str()),
    );
    for (nth, place) in shown(&page.lines) {
        let key = line(nth);
        body(canvas, key);
        let (left, right) = key.split_left(270.0);
        let words = [place.name.as_str(), place.region.as_str()];
        let kind = Some(place.waypoint.kind);
        waypoint(canvas, left, words, kind, [Theme::WHITE; 2]);
        let style = bold(PageCaps::ROW, Theme::WHITE).right();
        let far = writing.distance_or_dashes(place.distance);
        canvas.text_fitted(pt(right.right() - 10.0, key.centre().y), style, 100.0, &far);
    }
}
