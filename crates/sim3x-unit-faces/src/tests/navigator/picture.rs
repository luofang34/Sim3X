//! The pictures of procedures (190-01004-03 Rev. P, sec. 6.2 to 6.4).

use sim_glass::{Rect, Theme};
use sim3x_lines::Direction;
use sim3x_navigator::{
    ApproachFix, CourseBy, LegCourse, MapRange, Preview, PreviewAsked, PreviewCorner, PreviewMap,
    PreviewMark, PreviewRow, ProcedureKind, ProcedureTouch, Right, RowKind, SelectionKey, Touch,
    WaypointKind,
};

use super::bench::Bench;
use super::preview::ends_first;
use super::procedures::{opened, press_word, procedures, work};
use super::route::text;
use super::{Shots, ink};
use crate::navigator::AIRWAY;

/// A row of the list, and where its point lies, nautical miles from the middle of the map.
type Row = (PreviewRow, Option<[f32; 2]>);

const fn row(ident: sim3x_navigator::PointName, kind: RowKind) -> PreviewRow {
    PreviewRow {
        ident,
        kind,
        fix: None,
        course: None,
        is_arc: false,
        is_active: false,
    }
}

fn point(ident: &str, at: [f32; 2]) -> Row {
    let kind = RowKind::Waypoint(WaypointKind::Intersection);
    (row(text(ident), kind), Some(at))
}

fn fix(ident: &str, at: [f32; 2], fix: ApproachFix) -> Row {
    let (row, at) = point(ident, at);
    let fix = Some(fix);
    (PreviewRow { fix, ..row }, at)
}

fn arc(ident: &str, at: [f32; 2]) -> Row {
    let (row, at) = point(ident, at);
    let is_arc = true;
    (PreviewRow { is_arc, ..row }, at)
}

/// A leg that ends at no point: what ends it, or nothing if it is flown until the next begins.
fn heading(ident: &str, degrees: f64) -> Row {
    let course = LegCourse {
        by: CourseBy::Heading,
        direction: Direction::new(degrees).unwrap(),
        is_all: ident.is_empty(),
    };
    let course = Some(course);
    let row = row(text(ident), RowKind::Leg);
    (PreviewRow { course, ..row }, None)
}

/// One to an altitude, which is reached there.
fn climb(ident: &str, degrees: f64, at: [f32; 2]) -> Row {
    (heading(ident, degrees).0, Some(at))
}

/// The points of fig. 6-20 and 6-13, and those of fig. 6-6 with a turn onto a heading.
fn rows(key: &str) -> Vec<Row> {
    if key.starts_with("RNAV") || key.starts_with("ILS") || key.starts_with("VOR") {
        return vec![
            fix("MALTT", [20.0, 0.0], ApproachFix::Initial),
            point("GABBY", [4.0, 0.0]),
            point("SOREE", [0.0, 0.0]),
            fix("VUPCU", [-6.0, 0.0], ApproachFix::Final),
            fix("RW26", [-12.0, 0.0], ApproachFix::MissedPoint),
            climb("4700FT", 268.0, [-14.0, 0.0]),
            fix("UYEME", [-23.0, 11.0], ApproachFix::MissedHold),
            (row(text("UYEME"), RowKind::Hold), None),
        ];
    }
    if key.starts_with("MOTIF") {
        let station = |ident, at, kind| {
            let (row, at) = point(ident, at);
            let kind = RowKind::Waypoint(kind);
            (PreviewRow { kind, ..row }, at)
        };
        return vec![
            station("BDF", [-7.0, -5.0], WaypointKind::Vor),
            point("MOTIF", [1.0, -4.5]),
            point("MINOK", [2.5, -1.0]),
            station("JOT", [3.5, 1.5], WaypointKind::Vor),
            station("KMDW", [6.0, 5.0], WaypointKind::Airport),
        ];
    }
    vec![
        point("RW25", [5.0, 7.0]),
        climb("4551FT", 268.0, [4.6, 7.0]),
        heading("", 300.0),
        point("SNAKO", [-4.0, 7.4]),
        arc("ODCUY", [0.0, 0.0]),
        arc("GENTO", [1.6, -1.0]),
        point("JACKS", [0.0, -7.0]),
    ]
}

/// What the bench has to show of the procedure with this `key`, and beside an approach a way in
/// that was not chosen.
pub(super) fn preview(asked: PreviewAsked, key: &str) -> Preview {
    let rows = rows(key);
    let range = MapRange::of_at_least(if rows.len() == 8 { 10.0 } else { 4.0 });
    let miles = range.nautical_miles() as f32;
    let place = |at: [f32; 2]| at.map(|to| to / miles);
    let corner = |at, begins, is_aside| PreviewCorner {
        at: place(at),
        begins,
        is_active: false,
        is_aside,
    };
    let (aside, _) = point("DRYAD", [4.0, 9.0]);
    let asides = (rows.len() == 8).then_some([[0.0, 0.0], [4.0, 9.0], [-8.0, 30.0]]);
    let on_way = rows.iter().filter_map(|(row, at)| Some((*row, (*at)?)));
    let marks = on_way.clone().map(|(point, at)| (point, at, false));
    let marks = ends_first(marks.collect());
    let beside = asides.map(|[_, at, _]| (aside, at, true));
    let mut marks = marks.into_iter().chain(beside);
    let mut corners = on_way
        .enumerate()
        .map(|(nth, (_, at))| corner(at, nth == 0, false));
    let mut lines = asides.into_iter().flat_map(|way| {
        let way = way.into_iter().enumerate();
        way.map(|(nth, at)| corner(at, nth == 0, true))
    });
    let mut told = rows.iter().map(|(row, _)| *row).skip(asked.from);
    Preview {
        of: asked.of,
        count: rows.len(),
        from: asked.from,
        rows: std::array::from_fn(|_| told.next()),
        procedures: [None; 3],
        map: PreviewMap {
            range,
            marks: std::array::from_fn(|_| {
                let (point, at, is_aside) = marks.next()?;
                let at = place(at);
                Some(PreviewMark {
                    at,
                    point,
                    is_aside,
                })
            }),
            corners: std::array::from_fn(|_| corners.next().or_else(|| lines.next())),
            aircraft: None,
        },
    }
}

/// The picture of the approach from vectors.
pub(super) fn of_approach() -> Bench {
    let mut bench = opened(procedures());
    let kind = ProcedureTouch::Kind(ProcedureKind::Approach);
    work(&mut bench, "Approach", kind);
    let list = ProcedureTouch::Selection(SelectionKey::Procedure);
    work(&mut bench, "Approach", list);
    work(&mut bench, "RNAV 26", ProcedureTouch::Choose(2));
    let preview = ProcedureTouch::Selection(SelectionKey::Preview);
    work(&mut bench, "Preview", preview);
    bench
}

/// The picture of the arrival for all runways by way of DRYAD.
fn of_arrival() -> Bench {
    let mut bench = opened(procedures());
    let kind = ProcedureTouch::Kind(ProcedureKind::Arrival);
    work(&mut bench, "Arrival", kind);
    let list = ProcedureTouch::Selection(SelectionKey::Procedure);
    work(&mut bench, "Arrival", list);
    work(&mut bench, "MOTIF3", ProcedureTouch::Choose(2));
    let transition = ProcedureTouch::Selection(SelectionKey::Transition);
    work(&mut bench, "Transition", transition);
    work(&mut bench, "DRYAD", ProcedureTouch::Choose(1));
    let preview = ProcedureTouch::Selection(SelectionKey::Preview);
    work(&mut bench, "Preview", preview);
    bench
}

/// The picture of the departure from runway 25 by way of DRYAD.
fn of_departure() -> Bench {
    let mut bench = opened(procedures());
    let kind = ProcedureTouch::Kind(ProcedureKind::Departure);
    work(&mut bench, "Departure", kind);
    work(&mut bench, "SNAKO1", ProcedureTouch::Choose(0));
    work(&mut bench, "DRYAD", ProcedureTouch::Choose(1));
    work(&mut bench, "RW25", ProcedureTouch::Choose(1));
    let preview = ProcedureTouch::Selection(SelectionKey::Preview);
    work(&mut bench, "Preview", preview);
    bench
}

/// The three of them.
pub(super) fn shots() -> Shots {
    vec![
        ("plan_preview_satellite".to_owned(), of_approach()),
        ("plan_preview_departure".to_owned(), of_departure()),
        ("plan_preview_arrival".to_owned(), of_arrival()),
    ]
}

/// Fig. 6-20.
#[test]
fn the_points_of_an_approach_have_the_discs_of_what_they_are_for() {
    let mut bench = of_approach();
    let page = ink(&bench);
    for word in [
        "KTWF - RNAV 26",
        " GPS ",
        "LPV - Vectors",
        "Sequence",
        "Hold",
    ] {
        assert!(page.says(word), "{word}");
    }
    let list = |word: &str| {
        let words = page.words.iter().filter(|it| it.text == word);
        let mut listed = words.filter(|it| AIRWAY[0].contains(it.over.centre()));
        listed.next().unwrap_or_else(|| panic!("no {word}")).over
    };
    for (disc, ident) in [
        ("i", "MALTT"),
        ("f", "VUPCU"),
        ("m", "RW26"),
        ("h", "UYEME"),
    ] {
        let [disc, ident] = [disc, ident].map(list);
        assert!((disc.centre().y - ident.centre().y).abs() < 1.5);
        assert!(
            disc.x > ident.right() + 14.0,
            "a symbol has room between them"
        );
    }
    // Eight rows, each on a line of its own.
    let rows = [
        "MALTT", "GABBY", "SOREE", "VUPCU", "RW26", "4700FT", "UYEME", "Hold",
    ]
    .map(list);
    for pair in rows.windows(2) {
        assert!(pair[0].bottom() < pair[1].y, "{pair:?}");
    }
    assert!(!page.says("HDG 253\u{b0}"), "only what ends the leg");
    // The other way in is grey, and its point has no name.
    assert!(!page.says("DRYAD"));
    let on_map = |stroke: &&super::super::ink::Shape| {
        let Rect { x, y, w, h } = stroke.over;
        AIRWAY[1].contains(sim_glass::pt(x + w / 2.0, y + h / 2.0))
    };
    let greys = page.strokes.iter().filter(on_map);
    let greys = greys.filter(|stroke| stroke.colour == Theme::DISABLED);
    assert_eq!(greys.count(), 1);
    let activate = ProcedureTouch::Selection(SelectionKey::LoadAndActivate);
    let right = Right::LoadProcedure(ProcedureKind::Approach, SelectionKey::LoadAndActivate);
    let sim3x_navigator::Screen::Page(view) = bench.unit.screen().unwrap() else {
        panic!("it shows a page");
    };
    assert_eq!(view.right, right);
    press_word(&mut bench, "Activate", Touch::Procedures(activate));
}

/// Fig. 6-6.
#[test]
fn a_departure_stands_beside_its_map_with_its_arcs() {
    let mut bench = of_departure();
    let page = ink(&bench);
    assert!(page.says("KSLE RW25.SNAKO1.DRYAD"));
    let turn = page.word("HDG 285\u{b0}").over;
    assert!(AIRWAY[0].contains(turn.centre()), "{turn:?}");
    // The altitude also stands where it is reached.
    for place in AIRWAY {
        let words = page.words.iter().filter(|it| it.text == "4551FT");
        let there = words.filter(|it| place.contains(it.over.centre()));
        assert_eq!(there.count(), 1);
    }
    let arcs = page.words.iter().filter(|word| word.text == "DME Arc");
    assert_eq!(arcs.count(), 2);
    // Its end has a name on the map alone.
    assert!(AIRWAY[1].contains(page.word("ODCUY").over.centre()));
    assert_eq!(page.words.iter().filter(|it| it.text == "JACKS").count(), 2);
    let load = ProcedureTouch::Selection(SelectionKey::Load);
    press_word(&mut bench, "Load", Touch::Procedures(load));
}
