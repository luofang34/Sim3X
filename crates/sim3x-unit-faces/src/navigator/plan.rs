//! The pages with the flight plan (sec. 1.12, 4.1 to 4.3 and 5.6).

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{
    ApproachFix, Branch, Head, HeadLine, IdentView, LegMark, Place, PlanKey, PlanLine,
    PlanListView, PlanMenuView, PlanPageView, PlanTouch, PointLine, QuestionView, RowKind,
    SeveralView, Touch, WaypointKey, WaypointView,
};

use super::airway;
use super::catalog;
use super::columns::{self, VALUES};
use super::entered;
use super::entries::{EDGE, ROWS, TITLE, frame, row, shown, title};
use super::keys::Key;
use super::measured::{leg_end, measured};
use super::pads;
use super::preview;
use super::procedures;
use super::signs::{bare, body, direct, head, symbol, waypoint};
use super::sought;
use super::writing::{Writing, course, in_lines};
use crate::faces::bold;

/// The end of the title, where the columns have their names.
const COLUMNS: Point = pt(464.0, 14.0);
/// Where the mark of the leg that is flown runs, beside the keys of the points.
const LEG: f32 = 86.0;
/// The key of a point, and the figures beside it.
const POINT: [f32; 2] = [98.0, 230.0];
/// How far a point on an airway stands to the right, and where the line to these points runs.
const INSIDE: f32 = 22.0;
const BRANCH: f32 = 108.0;
/// The options of a waypoint and the keys of the menu, in three rows.
const OPTIONS: Rect = Rect::new(76.0, 28.0, 396.0, 218.0);
/// What stands on the page while something is asked, and its key.
const QUESTION: Rect = Rect::new(120.0, 30.0, 310.0, 190.0);
pub(super) const ACCEPT: Rect = Rect::new(215.0, 144.0, 120.0, 60.0);
/// What the question is about.
const ABOUT: Point = pt(275.0, 100.0);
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
        PlanPageView::Find(page) => sought::keys(page),
        PlanPageView::Direct(page) => super::direct::keys(page),
        PlanPageView::Parallel(page) => super::parallel::keys(page),
        PlanPageView::Hold(page) => super::hold::keys(page),
        PlanPageView::AirwayOptions(page) => airway::of_options(page),
        PlanPageView::Airway(page) => airway::keys(page),
        PlanPageView::AirwayList(page) => airway::of_list(page),
        PlanPageView::Columns(columns) => columns::keys(*columns),
        PlanPageView::Preview(_) => Vec::new(),
        PlanPageView::Catalog(page) => catalog::keys(page),
        PlanPageView::Number(number, entry) => pads::keys_of_plan(*number, entry),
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
        PlanPageView::Find(page) => sought::draw(canvas, page, writing),
        PlanPageView::Direct(page) => super::direct::draw(canvas, page, writing),
        PlanPageView::Parallel(page) => super::parallel::draw(canvas, page),
        PlanPageView::Hold(page) => super::hold::draw(canvas, page),
        PlanPageView::AirwayOptions(_) => airway::options(canvas),
        PlanPageView::Airway(page) => airway::draw(canvas, page),
        PlanPageView::AirwayList(page) => airway::list(canvas, page),
        PlanPageView::Columns(columns) => columns::draw(canvas, *columns),
        PlanPageView::Preview(page) => preview::draw(canvas, page),
        PlanPageView::Catalog(page) => catalog::draw(canvas, page),
        PlanPageView::Number(number, entry) => pads::of_plan(canvas, *number, entry),
    }
}

pub(super) fn heading(canvas: &mut Canvas<'_>, words: &str) {
    let at = pt(OPTIONS.centre().x, TITLE.y);
    canvas.text_fitted(at, bold(PageCaps::ROW, Theme::WHITE), 380.0, words);
}

fn line(nth: usize) -> Rect {
    row(ROWS, 3, nth)
}

fn point(nth: usize, shown: &PointLine) -> Rect {
    let [x, wide] = POINT;
    let inside = if shown.branch.is_some() { INSIDE } else { 0.0 };
    let Rect { y, h, .. } = line(nth);
    Rect::new(x + inside, y, wide - inside, h).inset(2.0)
}

/// The key for several legs is as wide as a point with its figures.
fn head_key(nth: usize) -> Rect {
    let Rect { y, h, .. } = line(nth);
    let [x, _] = POINT;
    let [values, wide] = VALUES;
    Rect::new(x, y, values + wide - x, h).inset(2.0)
}

fn of_head(nth: usize, shown: &HeadLine) -> Key {
    let touch = PlanTouch::Point(nth);
    match shown.head {
        Head::Airway { name, exit } => {
            let words = format!("Airway - {}", with_exit(name.as_str(), exit.as_str()));
            Key::words(head_key(nth), words, Touch::Plan(touch))
        }
        Head::Procedure(..) => bare(head_key(nth), touch),
    }
}

/// An airway with the point where the plan leaves it.
fn with_exit(airway: &str, exit: &str) -> String {
    format!("{airway}.{exit}")
}

fn of_list(page: &PlanListView) -> Vec<Key> {
    let lines = shown(&page.lines);
    let key = |(nth, shown): (usize, PlanLine)| match shown {
        PlanLine::Point(shown) => bare(point(nth, &shown), PlanTouch::Point(nth)),
        PlanLine::Head(shown) => of_head(nth, &shown),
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
    if let Some(waypoint) = page.direct {
        direct(canvas, pt(TITLE.x + 8.0, TITLE.y), Theme::MAGENTA);
        let at = pt(TITLE.x + 28.0, TITLE.y);
        canvas.text_fitted(at, style.left(), 200.0, waypoint.ident.as_str());
    } else {
        let end = |ident: &str| if ident.is_empty() { "______" } else { ident }.to_owned();
        let [from, to] = page.ends.map(|ident| end(ident.as_str()));
        measured(
            canvas,
            TITLE,
            style.left(),
            240.0,
            &format!("{from} / {to}"),
        );
    }
    let small = bold(PageCaps::SMALL, Theme::LABEL).right();
    canvas.text(COLUMNS, small, &columns::names(page.columns));
    for (nth, shown) in shown(&page.lines) {
        match shown {
            PlanLine::Point(shown) => {
                frame(canvas, line(nth));
                of_plan(canvas, nth, &shown, page.hold, writing);
            }
            PlanLine::Head(HeadLine {
                head: Head::Procedure(kind, loaded),
                ..
            }) => {
                body(canvas, head_key(nth));
                procedures::over_legs(canvas, head_key(nth), kind, &loaded);
            }
            PlanLine::Head(_) | PlanLine::Add => {}
        }
    }
    branches(canvas, page);
    leg(canvas, page);
}

/// The line from the key for several legs to each of their points (fig. 4-27).
fn branches(canvas: &mut Canvas<'_>, page: &PlanListView) {
    for (nth, shown) in shown(&page.lines) {
        let PlanLine::Point(shown) = shown else {
            continue;
        };
        let Some(branch) = shown.branch else {
            continue;
        };
        let Rect { y, h, .. } = line(nth);
        let middle = y + h / 2.0;
        let way = [
            pt(BRANCH, y),
            pt(BRANCH, middle),
            pt(point(nth, &shown).x, middle),
        ];
        canvas.path(&way, 1.5, Theme::WHITE);
        if branch == Branch::GoesOn {
            canvas.line(pt(BRANCH, middle), pt(BRANCH, y + h), 1.5, Theme::WHITE);
        }
    }
}

/// A point of the plan with its figures. The one to which the aircraft flies is magenta.
fn of_plan(
    canvas: &mut Canvas<'_>,
    nth: usize,
    shown: &PointLine,
    hold: Option<sim3x_navigator::HoldShown>,
    writing: &Writing,
) {
    let is_next = matches!(shown.leg, Some(LegMark::To | LegMark::Direct));
    let of = |colour| if is_next { Theme::MAGENTA } else { colour };
    let place = point(nth, shown);
    body(canvas, place);
    let kind = match shown.kind {
        RowKind::Waypoint(kind) => Some(kind),
        RowKind::AlongTrack
        | RowKind::Hold
        | RowKind::Leg
        | RowKind::Airway { .. }
        | RowKind::Procedure(_) => None,
    };
    let ident = shown.ident.as_str();
    if let Some(flown) = &shown.course {
        leg_course(canvas, place, &course(flown), (ident, of(Theme::CYAN)));
    } else {
        let colours = [of(Theme::CYAN), Theme::WHITE];
        waypoint(canvas, place, [ident, shown.name.as_str()], kind, colours);
    }
    let fix = shown.fix.map(ApproachFix::as_str);
    let marks: Vec<&str> = fix
        .into_iter()
        .chain(shown.is_beside.then_some("-P"))
        .collect();
    let style = bold(PageCaps::ROW, of(Theme::WHITE)).right();
    canvas.text(
        pt(place.right() - 26.0, place.y + 20.0),
        style,
        &marks.join(" "),
    );
    if is_next
        && shown.kind == RowKind::Hold
        && let Some(hold) = hold
    {
        let (words, colour) = super::guidance::hold_text(hold);
        let style = bold(PageCaps::SMALL, colour).right();
        canvas.text_fitted(pt(place.right() - 8.0, place.y + 20.0), style, 96.0, &words);
    }
    columns::figures(canvas, place.y, &shown.values, is_next, writing);
}

/// A leg that leads to no waypoint: what is flown stands over what ends it (fig. 6-7).
fn leg_course(canvas: &mut Canvas<'_>, place: Rect, flown: &str, (end, colour): (&str, Rgba8)) {
    let left = place.x + 10.0;
    let room = place.w - 18.0;
    let small = bold(PageCaps::LABEL, Theme::WHITE).left();
    canvas.text_fitted(pt(left, place.y + place.h * 0.26), small, room, flown);
    let large = bold(PageCaps::VALUE, colour).left();
    leg_end(canvas, pt(left, place.y + place.h * 0.68), large, room, end);
}

/// The leg that is flown, from the point where it begins to the one where it ends. The list
/// may have been moved so that only one of them is in view.
fn leg(canvas: &mut Canvas<'_>, page: &PlanListView) {
    const WIDE: f32 = 2.5;
    // Where the key of the marked line begins.
    let marked = |wanted: LegMark| {
        shown(&page.lines).find_map(|(nth, shown)| {
            let (leg, x) = match shown {
                PlanLine::Point(line) => (line.leg, point(nth, &line).x - 2.0),
                PlanLine::Head(line) => (line.leg, POINT[0]),
                PlanLine::Add => (None, 0.0),
            };
            let at = pt(x, line(nth).centre().y);
            (leg == Some(wanted)).then_some(at)
        })
    };
    if let Some(at) = marked(LegMark::Direct) {
        canvas.line(
            pt(LEG - 4.0, at.y),
            pt(at.x - 6.0, at.y),
            WIDE,
            Theme::MAGENTA,
        );
        return head(canvas, at, Theme::MAGENTA);
    }
    let [from, to] = [marked(LegMark::From), marked(LegMark::To)];
    if from.is_none() && to.is_none() {
        return;
    }
    let top = from.map_or(ROWS.y, |at| at.y);
    let foot = to.map_or(ROWS.bottom(), |at| at.y);
    canvas.line(pt(LEG, top), pt(LEG, foot), WIDE, Theme::MAGENTA);
    if let Some(at) = from {
        canvas.line(pt(LEG, at.y), at, WIDE, Theme::MAGENTA);
    }
    if let Some(at) = to {
        canvas.line(pt(LEG, at.y), pt(at.x - 6.0, at.y), WIDE, Theme::MAGENTA);
        head(canvas, at, Theme::MAGENTA);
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
            PlanKey::HoldHere => place(0, 2),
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
        Key::words(place, in_lines(page.words(*key)), touch).working(*works)
    };
    page.keys.iter().map(key).collect()
}

/// The window of a question in the words `asked`, with what it is `about` under them.
pub(super) fn window(canvas: &mut Canvas<'_>, asked: &str, about: &str) {
    let edge = Some((2.0, Theme::EDGE));
    canvas.rounded(QUESTION, 6.0, Some(Theme::WINDOW), edge);
    let style = bold(PageCaps::TITLE, Theme::WHITE);
    let at = pt(QUESTION.centre().x, QUESTION.y + 24.0);
    canvas.text_fitted(at, style, QUESTION.w - 20.0, asked);
    canvas.text_fitted(ABOUT, style, QUESTION.w - 20.0, about);
}

fn question(canvas: &mut Canvas<'_>, page: &QuestionView) {
    window(canvas, page.words(), "");
    let Some(point) = page.point() else {
        return;
    };
    let (at, style) = (ABOUT, bold(PageCaps::TITLE, Theme::WHITE));
    if let Some(airway) = page.airway {
        let whole = with_exit(airway.as_str(), point.ident.as_str());
        return canvas.text(at, style, &whole);
    }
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
    head(canvas, pt(at.x + 13.0, at.y), Theme::MAGENTA);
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
    entered::ground(canvas, IDENT);
    let entered = page.entry.text();
    let entered = entered.as_str();
    let found = page.found.as_ref().map(|place| place.waypoint);
    let whole = found
        .as_ref()
        .map_or("", |waypoint| waypoint.ident.as_str());
    let rest = whole.strip_prefix(entered).unwrap_or_default();
    entered::name(canvas, IDENT, &page.entry, rest);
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
        measured(
            canvas,
            pt(right.right() - 10.0, key.centre().y),
            style,
            100.0,
            &far,
        );
    }
}
