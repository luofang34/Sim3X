//! The pictures of the plan and of an airway (190-01004-03 Rev. P, sec. 4.2.2 and 4.3.9).

use sim_glass::{Rect, Theme};
use sim3x_lines::Direction;
use sim3x_navigator::{
    AirwayTouch, CourseBy, LegCourse, LoadedProcedure, MapRange, PREVIEW_CORNERS, PREVIEW_MARKS,
    PlanKey, PlanTouch, Preview, PreviewAsked, PreviewCorner, PreviewMap, PreviewMark, PreviewOf,
    PreviewRow, PreviewTouch, ProcedureKind, RowKind, Touch, WaypointKind,
};

use super::super::ink::Ink;
use super::airway::from_ubg;
use super::bench::Bench;
use super::planning::{planning, press, press_word};
use super::route::text;
use super::{Shots, ink};
use super::{hold, picture};
use crate::navigator::{AIRWAY, PLACE, PLAN};

/// The points of a way from the south to the north with where they lie, nautical miles from its
/// middle.
const WAY: [(&str, WaypointKind, [f32; 2]); 6] = [
    ("KSLE", WaypointKind::Airport, [-18.0, -58.0]),
    ("UBG", WaypointKind::Vor, [-14.0, -30.0]),
    ("NOONS", WaypointKind::Intersection, [-10.0, -12.0]),
    ("LAPEL", WaypointKind::Intersection, [-7.0, -4.0]),
    ("LSO", WaypointKind::Ndb, [0.0, 26.0]),
    ("KOLM", WaypointKind::Airport, [20.0, 58.0]),
];

/// The points of a way in the order in which they get their names: its ends before the others.
pub(super) fn ends_first<T>(mut points: Vec<T>) -> Vec<T> {
    if let Some(last) = points.pop() {
        points.insert(1.min(points.len()), last);
    }
    points
}

/// What the bench has to show: that way, whose leg to the third point is flown in the plan.
pub(super) fn preview(asked: PreviewAsked) -> Preview {
    if let PreviewOf::Procedure(way) = asked.of {
        return picture::preview(asked, way.key.as_str());
    }
    if let PreviewOf::Hold(at, _) = asked.of {
        return hold::preview(asked, at.name());
    }
    let is_plan = asked.of == PreviewOf::Plan;
    let range = asked.range.unwrap_or(MapRange::of_at_least(40.0));
    let miles = range.nautical_miles() as f32;
    let points = WAY.iter().enumerate().map(|(nth, (ident, kind, at))| {
        let row = PreviewRow {
            ident: text(ident),
            kind: RowKind::Waypoint(*kind),
            fix: None,
            course: None,
            is_arc: false,
            is_active: is_plan && nth == 2,
        };
        (row, at.map(|to| to / miles))
    });
    let mut rows = points.clone().map(|(row, _)| row).skip(asked.from);
    let marks = ends_first(points.clone().collect());
    let (flown, others): (Vec<_>, Vec<_>) = marks.into_iter().partition(|(row, _)| row.is_active);
    let mut marks = flown
        .into_iter()
        .chain(others)
        .map(|(point, at)| PreviewMark {
            at,
            point,
            is_aside: false,
        });
    // The leg that is flown is a line of its own.
    let mut corners = points.clone().enumerate().flat_map(|(nth, (row, at))| {
        let corner = |begins, is_active| PreviewCorner {
            at,
            begins,
            is_active,
            is_aside: false,
        };
        let is_turned = is_plan && (nth == 1 || nth == 2);
        let again = is_turned.then_some(corner(true, false));
        [Some(corner(nth == 0, row.is_active)), again]
            .into_iter()
            .flatten()
    });
    Preview {
        of: asked.of,
        count: WAY.len(),
        from: asked.from,
        rows: std::array::from_fn(|_| rows.next()),
        procedures: [None; 3],
        map: PreviewMap {
            range,
            marks: std::array::from_fn::<_, PREVIEW_MARKS, _>(|_| marks.next()),
            corners: std::array::from_fn::<_, PREVIEW_CORNERS, _>(|_| corners.next()),
            aircraft: is_plan.then(|| ([-12.5 / miles, -22.0 / miles], Direction::new(12.0).ok())),
        },
    }
}

pub(super) fn of_plan() -> Bench {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Menu));
    let key = PlanTouch::Key(PlanKey::Preview);
    press_word(&mut bench, "Preview", key);
    bench
}

fn of_airway() -> Bench {
    let mut bench = from_ubg();
    for _ in 0..2 {
        press(
            &mut bench,
            Touch::Plan(PlanTouch::Airway(AirwayTouch::Row(0))),
        );
    }
    press_word(
        &mut bench,
        "Preview",
        PlanTouch::Airway(AirwayTouch::Preview),
    );
    bench
}

/// The picture of the plan on another scale.
pub(super) fn shots() -> Shots {
    let mut near = of_plan();
    for _ in 0..2 {
        press(&mut near, Touch::Plan(PlanTouch::Preview(PreviewTouch::In)));
    }
    vec![("plan_preview_near".to_owned(), near)]
}

/// A place of the page on the screen.
pub(super) fn on_screen(of: Rect) -> Rect {
    Rect::new(of.x + PLACE.x, of.y + PLACE.y, of.w, of.h)
}

/// The words that stand on the map `map`.
pub(super) fn on_map(page: &Ink, map: Rect) -> Vec<String> {
    let map = on_screen(map);
    let words = page.words.iter();
    let words = words.filter(|word| map.contains(word.over.centre()));
    words.map(|word| word.text.clone()).collect()
}

/// The words in the list of the plan.
fn in_list(page: &Ink) -> Ink {
    let words = page.words.iter();
    let words = words.filter(|word| word.over.x < PLAN[1].x && word.over.x > PLAN[0].x);
    Ink {
        words: words.cloned().collect(),
        ..Ink::default()
    }
}

// Fig. 4-70.
#[test]
fn the_plan_stands_beside_its_map_with_the_leg_that_is_flown() {
    let mut bench = of_plan();
    let page = ink(&bench);
    let listed = in_list(&page);
    for word in ["Flight Plan Preview", "KSLE", "UBG", "KOLM"] {
        assert_eq!(listed.word(word).colour, Theme::WHITE, "{word}");
    }
    assert_eq!(listed.word("NOONS").colour, Theme::MAGENTA);
    let words = on_map(&page, PLAN[1]);
    for word in ["N", "40 NM", "KSLE", "NOONS", "KOLM"] {
        assert!(words.iter().any(|shown| shown == word), "{word}: {words:?}");
    }
    let on = |colour| {
        let strokes = page.strokes.iter();
        let strokes = strokes.filter(move |stroke| stroke.colour == colour);
        strokes.filter(|stroke| PLAN[1].contains(stroke.over.centre()))
    };
    // The other signs in magenta are lower than the leg.
    let mut flown = on(Theme::MAGENTA).filter(|stroke| stroke.over.h > 20.0);
    let leg = flown.next().unwrap().over;
    assert!(flown.next().is_none(), "one leg is flown");
    let meets = |one: f32, other: f32| (one - other).abs() < 0.1;
    let mut others = on(Theme::WHITE).map(|stroke| stroke.over);
    assert!(others.clone().any(|line| meets(line.bottom(), leg.y)));
    assert!(others.any(|line| meets(line.y, leg.bottom())));
    let closer = PlanTouch::Preview(PreviewTouch::In);
    press_word(&mut bench, "In", closer);
    assert!(on_map(&ink(&bench), PLAN[1]).contains(&"25 NM".to_owned()));
}

// Fig. 4-26.
#[test]
fn an_airway_stands_beside_its_map_with_its_ends_in_the_title() {
    let mut bench = of_airway();
    let page = ink(&bench);
    assert!(page.says("UBG.V165.BTG") && page.says("Sequence"));
    assert!(on_map(&page, AIRWAY[1]).contains(&"V165".to_owned()));
    press_word(&mut bench, "Load", PlanTouch::Airway(AirwayTouch::Load));
}

/// Two plates never lie on each other, and none leaves the map.
#[test]
fn the_names_on_the_map_can_be_read() {
    let mut bench = of_plan();
    for _ in 0..4 {
        let page = ink(&bench);
        let map = PLAN[1];
        let words = page.words.iter();
        let words: Vec<_> = words
            .filter(|word| map.contains(word.over.centre()))
            .collect();
        for (nth, word) in words.iter().enumerate() {
            let one = word.over;
            assert!(one.x >= map.x && one.right() <= map.right(), "{word:?}");
            for other in &words[nth + 1..] {
                let two = other.over;
                let aside = one.x >= two.right() || two.x >= one.right();
                let above = one.y >= two.bottom() || two.y >= one.bottom();
                assert!(aside || above, "{word:?} {other:?}");
            }
        }
        press(
            &mut bench,
            Touch::Plan(PlanTouch::Preview(PreviewTouch::Out)),
        );
    }
}

/// A place on the map is as far from another as its scale says.
#[test]
fn the_maps_are_as_wide_as_the_unit_counts_on() {
    let airway = PreviewOf::Airway {
        airway: text("V165"),
        entry: super::route::waypoint("UBG", WaypointKind::Vor),
        exit: text("OLM"),
    };
    for (map, of) in [PLAN[1], AIRWAY[1]].iter().zip([PreviewOf::Plan, airway]) {
        let [wide, high] = of.window();
        assert!((map.w / wide - map.h / high).abs() < 0.01);
    }
}

/// Fig. 4-82.
#[test]
fn what_is_flown_stands_over_what_ends_a_leg_without_a_waypoint() {
    let mut bench = of_plan();
    let mut rows = bench.inputs.preview.iter_mut().flat_map(|it| &mut it.rows);
    let row = rows.nth(1).unwrap().as_mut().unwrap();
    row.kind = RowKind::Leg;
    row.ident = text("540FT");
    row.course = Some(LegCourse {
        by: CourseBy::Heading,
        direction: Direction::new(118.0).unwrap(),
        is_all: false,
    });
    bench.unit.step(&bench.inputs, 0.25);
    let page = in_list(&ink(&bench));
    let [before, heading, end, after] =
        ["KSLE", "HDG 103\u{b0}", "540FT", "NOONS"].map(|word| page.word(word).over);
    assert!((heading.x - end.x).abs() < 2.0);
    assert!(end.h < before.h, "smaller than the name of a waypoint");
    let gap = end.y - heading.bottom();
    assert!(gap > 2.5, "{heading:?} {end:?}");
    // The two lines stand closer together than two legs.
    assert!(heading.y - before.bottom() > gap, "{before:?} {heading:?}");
    assert!(after.y - end.bottom() > gap, "{end:?} {after:?}");
}

/// Fig. 4-82.
#[test]
fn a_procedure_stands_over_its_points_in_two_lines() {
    let mut bench = of_plan();
    let preview = bench.inputs.preview.as_mut().unwrap();
    preview.procedures[0] = Some(LoadedProcedure {
        airport: text("KPDX"),
        name: text("RW10R.LAVAA5.YKM"),
        level: None,
    });
    let row = preview.rows[1].as_mut().unwrap();
    row.kind = RowKind::Procedure(ProcedureKind::Departure);
    row.ident = text("");
    bench.unit.step(&bench.inputs, 0.25);
    let page = in_list(&ink(&bench));
    let [before, first, second, after] =
        ["KSLE", "Departure - KPDX", "RW10R.LAVAA5.YKM", "NOONS"].map(|word| page.word(word).over);
    for [over, under] in [[before, first], [first, second], [second, after]] {
        assert!(under.y - over.bottom() > 2.0, "{over:?} {under:?}");
    }
    assert!((first.centre().x - second.centre().x).abs() < 1.0);
}
