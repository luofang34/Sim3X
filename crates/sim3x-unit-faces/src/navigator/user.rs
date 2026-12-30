//! The pages with the waypoints of the crew (sec. 7.7 and 7.8).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{
    CoordinateEntry, InfoTouch, InfoView, PlacedBy, PositionFormat, Touch, UserDraftView,
    UserListView, UserNameView, UserNumber, UserPlaceView, UserPointView, UserQuestion, UserTouch,
    UserView, WaypointKind, WrittenAngle,
};

use super::direct::{EDGE, chosen_tab, tab_frame};
use super::entered::{self, Around};
use super::entries::{frame, row, rule, shown, way};
use super::info::way as way_there;
use super::keys::{Key, Look, Way};
use super::measured::measured;
use super::pads::{digits, entry, erase, figures, named_field, of_identifier, point, slider};
use super::plan::{ACCEPT, heading, window};
use super::settings::title;
use super::signs::{body, symbol, waypoint};
use super::writing::{Writing, degrees, radial};
use crate::faces::bold;

/// The page of one (fig. 7-21): its name, the four places under it, and at the right the way
/// there, from where it is told, and the key to all of them.
const CHOSEN: Rect = Rect::new(76.0, 8.0, 230.0, 74.0);
const UNDER: Rect = Rect::new(76.0, 90.0, 230.0, 156.0);
const THERE: Rect = Rect::new(318.0, 8.0, 148.0, 66.0);
const REFERENCE: Rect = Rect::new(318.0, 80.0, 148.0, 76.0);
const ALL: Rect = Rect::new(324.0, 164.0, 138.0, 82.0);
/// The list (fig. 7-22), in the frame that grows out of the tab at its left.
const TAB: Rect = Rect::new(72.0, 30.0, 82.0, 46.0);
const FRAME: Rect = Rect::new(152.0, 25.0, 324.0, 225.0);
pub(super) const LIST: Rect = Rect::new(158.0, 31.0, 312.0, 213.0);
/// How wide the way there is in a row of it.
const WAY: f32 = 104.0;
/// The two keys of the menu (fig. 7-23), and those of the page for one more (fig. 7-24).
const MENU: Rect = Rect::new(148.0, 92.0, 252.0, 84.0);
const DRAFT: Rect = Rect::new(76.0, 28.0, 392.0, 218.0);
/// The ways to tell a place, the keys for it and the part of the world under them (fig. 7-26 and
/// 7-27).
const WAYS: Rect = Rect::new(100.0, 30.0, 344.0, 62.0);
const PARTS: Rect = Rect::new(84.0, 124.0, 376.0, 66.0);
const PAIRS: Rect = Rect::new(130.0, 104.0, 284.0, 140.0);
const SPOT: Rect = Rect::new(172.0, 112.0, 200.0, 88.0);
const AREA: Point = pt(272.0, 218.0);
/// The keypad for a latitude and a longitude (fig. 7-28).
const HEMISPHERE: Rect = Rect::new(81.0, 10.0, 62.0, 62.0);
const FIELD: Rect = Rect::new(150.0, 8.0, 176.0, 66.0);
const LEFT: Rect = Rect::new(334.0, 10.0, 64.0, 62.0);
const RIGHT: Rect = Rect::new(404.0, 10.0, 64.0, 62.0);
/// How wide each sign in that field is.
const SIGN: f32 = 14.0;

const fn touch(touch: UserTouch) -> Touch {
    Touch::User(touch)
}

fn valued(place: Rect, name: &str, value: String, by: UserTouch) -> Key {
    Key::new(place, Look::Value(name.to_owned(), value), touch(by))
}

/// The keys of the page of one.
pub(super) fn of_point(page: &UserPointView) -> Vec<Key> {
    let choose = Touch::Info(InfoTouch::Waypoint);
    let place = |column, row| UNDER.cell([2, 2], [column, row], 8.0);
    vec![
        match page.chosen {
            Some(_) => Key::new(CHOSEN, Look::Bare, choose),
            None => Key::words(CHOSEN, InfoView::EMPTY, choose),
        },
        Key::words(place(0, 0), "Edit", touch(UserTouch::Edit)).working(page.is_stored),
        Key::words(place(1, 0), "Delete", touch(UserTouch::Delete)).working(page.is_stored),
        Key::words(place(0, 1), "Preview", Touch::Info(InfoTouch::Preview))
            .working(page.chosen.is_some()),
        Key::words(ALL, "View All", touch(UserTouch::ViewAll)),
    ]
}

pub(super) fn point_page(canvas: &mut Canvas<'_>, page: &UserPointView, writing: &Writing) {
    if let Some(chosen) = &page.chosen {
        body(canvas, CHOSEN);
        let words = [chosen.ident.as_str(), page.comment.as_str()];
        let colours = [Theme::CYAN, Theme::WHITE];
        waypoint(canvas, CHOSEN, words, Some(chosen.kind), colours);
    }
    way_there(
        canvas,
        THERE,
        (page.distance, page.bearing, page.ahead),
        writing,
    );
    let label = bold(PageCaps::LABEL, Theme::LABEL);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    if let Some(from) = &page.reference {
        rule(canvas, REFERENCE);
        let line = |nth| REFERENCE.inset(4.0).cell([1, 3], [0, nth], 0.0);
        canvas.text_fitted(line(0).centre(), label, REFERENCE.w, "Reference WPT");
        let at = line(1).centre();
        canvas.text_fitted(pt(at.x - 14.0, at.y), style, 80.0, from.ident.as_str());
        symbol(canvas, pt(at.x + 36.0, at.y), from.kind);
        let last = line(2);
        let far = writing.distance_or_dashes(from.distance);
        let at = pt(last.x, last.centre().y);
        measured(canvas, at, style.left(), 74.0, &far);
        let at = pt(last.right(), at.y);
        measured(canvas, at, style.right(), 64.0, &radial(from.bearing));
    }
    let used = UNDER.cell([2, 2], [1, 1], 8.0);
    let line = |nth| used.cell([1, 3], [0, nth], 0.0).centre();
    canvas.text_fitted(line(0), label, used.w, "Used WPTs");
    if let Some([count, room]) = page.used {
        canvas.text_fitted(line(1), style, used.w, &count.to_string());
        let over = used.cell([1, 3], [0, 2], 0.0);
        let ends = [-24.0, 24.0].map(|aside| pt(over.centre().x + aside, over.y));
        canvas.path(&ends, 1.5, Theme::RULE);
        canvas.text_fitted(line(2), style, used.w, &room.to_string());
    }
}

pub(super) fn keys(page: &UserView, writing: &Writing) -> Vec<Key> {
    match page {
        UserView::List(page) => shown(&page.lines)
            .map(|(nth, _)| Key::new(halves(nth)[0], Look::Bare, touch(UserTouch::Row(nth))))
            .collect(),
        UserView::Menu(has_some, filter) => {
            let place = |column| MENU.cell([2, 1], [column, 0], 20.0);
            let [label, _] = UserView::FILTER;
            let delete = Key::words(place(1), "Delete\nAll", touch(UserTouch::DeleteAll));
            vec![
                valued(
                    place(0),
                    label,
                    filter.as_str().to_owned(),
                    UserTouch::Filter,
                ),
                delete.working(*has_some),
            ]
        }
        UserView::Asks(_) => vec![Key::words(ACCEPT, "OK", touch(UserTouch::Accept))],
        UserView::Draft(page) => of_draft(page, writing),
        UserView::Name(page) => {
            let mut keys = of_identifier(&page.keys);
            keys.push(erase());
            keys
        }
        UserView::Comment(page) => {
            let mut keys = of_identifier(&page.keys);
            keys.push(erase());
            keys
        }
        UserView::Preview(_) => Vec::new(),
        UserView::Place(page) => of_place(page, writing),
        UserView::Number(_, entered) => {
            let mut keys = digits();
            if entered.has_point() {
                keys.push(point());
            }
            keys
        }
        UserView::Coordinates(entry, _) => {
            let mut keys = figures();
            let other = entry.hemisphere();
            let turn = Key::words(HEMISPHERE, other, touch(UserTouch::Hemisphere));
            keys.push(turn.sized(PageCaps::VALUE));
            for (place, way) in [(LEFT, Way::Left), (RIGHT, Way::Right)] {
                let is_right = way == Way::Right;
                let look = Look::Arrow(way, "");
                keys.push(Key::new(place, look, touch(UserTouch::Cursor { is_right })));
            }
            keys
        }
    }
}

/// The parts of a row of the list: the key with the waypoint, and the way there.
fn halves(nth: usize) -> [Rect; 2] {
    let inside = row(LIST, 3, nth).inset(3.0);
    let (named, there) = inside.split_left(inside.w - WAY);
    [named, there]
}

fn of_draft(page: &UserDraftView, writing: &Writing) -> Vec<Key> {
    let [upper, middle, lower] = [0, 1, 2].map(|nth| DRAFT.cell([1, 3], [0, nth], 6.0));
    let third = |column| upper.cell([3, 1], [column, 0], 6.0);
    let half = |row: Rect, column| row.cell([2, 1], [column, 0], 6.0);
    let switch = |place, name: &str, is_on, by| {
        Key::new(place, Look::Switch(name.to_owned(), is_on), touch(by))
    };
    let height = writing.height_or_dashes(page.elevation_ft);
    let number = UserNumber::Elevation;
    let comment = page.comment.map_or_else(
        || comment(&page.place, writing),
        |text| text.as_str().to_owned(),
    );
    vec![
        Key::new(third(0), Look::Bare, touch(UserTouch::Name)),
        switch(third(1), "Airport", page.is_airport, UserTouch::Airport),
        Key::words(third(2), "Preview", touch(UserTouch::Preview)),
        valued(half(middle, 0), "Comment", comment, UserTouch::Comment),
        switch(
            half(middle, 1),
            "Temporary",
            page.is_temporary,
            UserTouch::Temporary,
        ),
        Key::new(half(lower, 0), Look::Bare, touch(UserTouch::Place)),
        valued(
            half(lower, 1),
            number.as_str(),
            height,
            UserTouch::Number(number),
        )
        .working(page.is_airport),
    ]
}

/// What the unit writes by itself under the name (fig. 7-24).
fn comment(place: &UserPlaceView, writing: &Writing) -> String {
    match (place.by, place.from, place.radials, place.distance) {
        (PlacedBy::Distance, [Some(from), _], [Some(radial), _], Some(far)) => {
            let radial = degrees(Some(radial.direction));
            let radial = radial.trim_end_matches('\u{b0}');
            format!("{}{radial} / {}", from.as_str(), writing.whole_miles(far))
        }
        _ => "____".to_owned(),
    }
}

fn of_place(page: &UserPlaceView, writing: &Writing) -> Vec<Key> {
    let mut keys: Vec<Key> = PlacedBy::ALL
        .iter()
        .enumerate()
        .map(|(nth, by)| {
            let look = Look::Switch(by.as_str().to_owned(), *by == page.by);
            let place = WAYS.cell([3, 1], [nth, 0], 10.0);
            Key::new(place, look, touch(UserTouch::By(*by)))
        })
        .collect();
    let named = page.from.map(|from| {
        let name = from.map(|from| from.as_str().to_owned());
        name.unwrap_or_else(|| "____".to_owned())
    });
    let mut told = page.radials.map(radial).into_iter().zip(named).enumerate();
    let from = |place, nth: usize, name| {
        let label = UserPlaceView::FROM.get(nth).copied().unwrap_or_default();
        valued(place, label, name, UserTouch::From(nth))
    };
    let on = |place, nth, value| {
        let number = UserNumber::Radial(nth);
        valued(place, number.as_str(), value, UserTouch::Number(number))
    };
    match page.by {
        PlacedBy::Radials => {
            for (nth, (radial, name)) in told {
                let place = |column| PAIRS.cell([2, 2], [column, nth], 10.0);
                keys.extend([from(place(0), nth, name), on(place(1), nth, radial)]);
            }
        }
        PlacedBy::Distance => {
            let place = |column| PARTS.cell([3, 1], [column, 0], 10.0);
            if let Some((nth, (radial, name))) = told.next() {
                keys.extend([from(place(0), nth, name), on(place(1), nth, radial)]);
            }
            let (number, far) = (
                UserNumber::Distance,
                writing.distance_or_dashes(page.distance),
            );
            keys.push(valued(
                place(2),
                number.as_str(),
                far,
                UserTouch::Number(number),
            ));
        }
        PlacedBy::Spot => keys.push(Key::new(SPOT, Look::Bare, touch(UserTouch::Coordinates))),
    }
    keys
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &UserView, writing: &Writing) {
    match page {
        UserView::List(page) => list(canvas, page, writing),
        UserView::Menu(..) => heading(canvas, UserView::MENU),
        UserView::Asks(question) => {
            let about = match question {
                UserQuestion::Delete(name) => format!("{}?", name.as_str()),
                UserQuestion::DeleteAll => String::new(),
            };
            window(canvas, question.words(), &about);
        }
        UserView::Draft(page) => draft(canvas, page, writing),
        UserView::Name(page) => name(canvas, page),
        UserView::Comment(page) => {
            named_field(canvas, "Comment", &page.entry);
            slider(canvas, &page.keys, false);
        }
        UserView::Preview(page) => preview(canvas, page),
        UserView::Place(page) => {
            title(canvas, UserView::PLACE);
            if page.by == PlacedBy::Spot {
                let lines = in_two_lines(page);
                two_lines(canvas, SPOT, UserPlaceView::POSITION, lines);
            }
            let style = bold(PageCaps::ROW, Theme::WHITE);
            if page.by != PlacedBy::Radials {
                canvas.text_fitted(AREA, style, 300.0, page.area.as_str());
            }
        }
        UserView::Number(number, entered) => {
            let around = Around::unit(writing.unit_of_user(*number));
            entry(canvas, number.as_str(), entered, around);
        }
        UserView::Coordinates(entry, _) => coordinates(canvas, entry),
    }
}

/// What stands on the key 'FRMT' under its name (fig. 7-28).
pub(super) const fn format(format: PositionFormat) -> &'static str {
    match format {
        PositionFormat::Degrees => "D.D\u{b0}",
        PositionFormat::Seconds => "D\u{b0}M'S\"",
        _ => "D\u{b0}M.M'",
    }
}

fn list(canvas: &mut Canvas<'_>, page: &UserListView, writing: &Writing) {
    title(canvas, UserListView::TITLE);
    if let Some(ends) = &page.ends {
        tab_frame(canvas, FRAME);
        chosen_tab(canvas, TAB, FRAME);
        let style = bold(PageCaps::LABEL, Theme::BLACK);
        for (nth, name) in ends.iter().enumerate() {
            let at = TAB.cell([1, 2], [0, nth], 0.0).centre();
            canvas.text_fitted(at, style, TAB.w - 10.0, name.as_str());
        }
    }
    for (nth, line) in shown(&page.lines) {
        let [named, there] = halves(nth);
        frame(canvas, row(LIST, 3, nth));
        body(canvas, named);
        let place = &line.place;
        let words = [place.waypoint.ident.as_str(), place.name.as_str()];
        let kind = Some(place.waypoint.kind);
        waypoint(canvas, named, words, kind, [Theme::WHITE; 2]);
        let to = (place.distance, line.bearing, place.ahead);
        way(canvas, there, to, writing);
    }
}

fn draft(canvas: &mut Canvas<'_>, page: &UserDraftView, writing: &Writing) {
    title(canvas, page.title());
    let [upper, lower] = [0, 2].map(|nth| DRAFT.cell([1, 3], [0, nth], 6.0));
    let place = upper.cell([3, 1], [0, 0], 6.0);
    body(canvas, place);
    let [label, value] = sim_glass::Ui::<Touch>::name_and_value(place);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(label.centre(), style, label.w, "User Identifier");
    let at = pt(place.x + 8.0, value.centre().y);
    let style = style.coloured(Theme::CYAN).left();
    canvas.text_fitted(at, style, place.w - 34.0, page.name.as_str());
    let at = pt(place.right() - 13.0, at.y);
    symbol(canvas, at, WaypointKind::User);
    let place = lower.cell([2, 1], [0, 0], 6.0);
    let lines = told(&page.place, writing);
    two_lines(canvas, place, "Position", lines);
}

/// Where a waypoint lies, in the two lines of the key that leads to it.
fn told(place: &UserPlaceView, writing: &Writing) -> [String; 2] {
    let name = |nth: usize| {
        let from = place.from.get(nth).copied().flatten();
        from.map_or_else(|| "____".to_owned(), |from| from.as_str().to_owned())
    };
    let [first, second] = place.radials.map(radial);
    match place.by {
        PlacedBy::Radials => [
            format!("{} {first}", name(0)),
            format!("{} {second}", name(1)),
        ],
        PlacedBy::Distance => {
            let far = writing.distance_or_dashes(place.distance);
            [name(0), format!("{first} {far}")]
        }
        PlacedBy::Spot => in_two_lines(place),
    }
}

fn in_two_lines(place: &UserPlaceView) -> [String; 2] {
    let lines = place.position.map(in_columns);
    lines.unwrap_or_else(|| ["____".to_owned(), "____".to_owned()])
}

/// The two lines, which are equally long: the latitude has fewer figures behind its letter.
fn in_columns(lines: [WrittenAngle; 2]) -> [String; 2] {
    let lines = lines.map(|line| line.to_string());
    let long = lines.iter().map(|line| line.chars().count()).max();
    let room = long.unwrap_or(0).saturating_sub(1);
    lines.map(|line| {
        let mut signs = line.chars();
        let letter = signs.next().unwrap_or(' ');
        let figures = signs.as_str();
        format!("{letter}{figures:>room$}")
    })
}

/// A key with a name and a value in two lines.
fn two_lines(canvas: &mut Canvas<'_>, place: Rect, name: &str, lines: [String; 2]) {
    body(canvas, place);
    let row = |nth| place.inset(4.0).cell([1, 3], [0, nth], 0.0).centre();
    let style = bold(PageCaps::ROW, Theme::WHITE);
    canvas.text_fitted(row(0), style, place.w - 12.0, name);
    for (nth, line) in lines.iter().enumerate() {
        let style = style.coloured(Theme::CYAN);
        measured(canvas, row(nth + 1), style, place.w - 12.0, line);
    }
}

fn name(canvas: &mut Canvas<'_>, page: &UserNameView) {
    named_field(canvas, UserView::NAME, &page.entry);
    slider(canvas, &page.keys, false);
}

fn preview(canvas: &mut Canvas<'_>, page: &UserDraftView) {
    title(canvas, "Preview User Waypoint");
    let card = DRAFT.inset(8.0);
    body(canvas, card);
    let line = |nth| card.inset(8.0).cell([1, 4], [0, nth], 2.0).centre();
    let label = bold(PageCaps::LABEL, Theme::LABEL);
    let value = bold(PageCaps::ROW, Theme::CYAN);
    let at = line(0);
    canvas.text_fitted(
        pt(at.x - 16.0, at.y),
        value,
        card.w - 40.0,
        page.name.as_str(),
    );
    symbol(canvas, pt(at.x + 56.0, at.y), WaypointKind::User);
    let coords = in_two_lines(&page.place);
    canvas.text_fitted(
        line(1),
        bold(PageCaps::ROW, Theme::WHITE),
        card.w - 16.0,
        &format!("{}  {}", coords[0], coords[1]),
    );
    let meta = match (page.is_airport, page.is_temporary) {
        (true, true) => "Airport / Temporary",
        (true, false) => "Airport",
        (false, true) => "Temporary",
        (false, false) => "User Waypoint",
    };
    canvas.text_fitted(line(2), label, card.w - 16.0, meta);
    let note = page
        .comment
        .as_ref()
        .map_or_else(|| page.place.area.as_str(), |c| c.as_str());
    canvas.text_fitted(
        line(3),
        bold(PageCaps::LABEL, Theme::WHITE),
        card.w - 16.0,
        note,
    );
}

/// The two lines of the field, with the sign that is entered next on a ground of its own.
fn coordinates(canvas: &mut Canvas<'_>, entry: &CoordinateEntry) {
    let cursor = entry.cursor();
    entered::ground(canvas, FIELD);
    let within = FIELD.inset(4.0);
    if cursor.is_none() {
        canvas.fill(within, Theme::CYAN);
    }
    for (nth, words) in in_columns(entry.lines()).iter().enumerate() {
        let row = within.cell([1, 2], [0, nth], 0.0);
        let from = row.centre().x - SIGN * words.chars().count() as f32 / 2.0;
        let signs = words.chars().enumerate();
        let entered = signs.filter(|(place, sign)| *place == 0 || sign.is_ascii_digit());
        let next = cursor.filter(|[line, _]| *line == nth);
        let next = next.and_then(|[_, sign]| entered.map(|(place, _)| place).nth(sign));
        let signs = words.chars().enumerate();
        for (place, sign) in signs.filter(|(_, sign)| *sign != ' ') {
            let cell = Rect::new(from + SIGN * place as f32, row.y, SIGN, row.h);
            let is_next = next == Some(place);
            if is_next {
                canvas.fill(cell, Theme::CYAN);
            }
            let ink = if is_next || cursor.is_none() {
                Theme::BLACK
            } else {
                Theme::CYAN
            };
            let style = bold(PageCaps::TITLE, ink);
            canvas.text_fitted(cell.centre(), style, SIGN - 0.5, &sign.to_string());
        }
    }
}

const _: () = assert!(
    LIST.y - FRAME.y > EDGE / 2.0 && FRAME.y + FRAME.h - LIST.y - LIST.h > EDGE / 2.0,
    "no row lies on the frame"
);
