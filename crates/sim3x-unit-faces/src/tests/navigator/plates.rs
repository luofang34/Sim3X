//! The names on the map of a preview, each on a plate beside its point.

use sim_glass::{Rect, Theme};
use sim3x_lines::Direction;
use sim3x_navigator::{PreviewMark, PreviewRow, RowKind, WaypointKind};

use super::super::ink::{Ink, Shape, common, lies_in};
use super::bench::Bench;
use super::nearest::ORANGE;
use super::preview::{of_plan, on_map, on_screen};
use super::route::text;
use super::{benches, ink, picture};
use crate::navigator::{AIRWAY, PLAN, room};

/// Where the map of a page is on the screen, if there is one on it.
fn map_of(page: &Ink) -> Option<Rect> {
    let is_ground = |map: &Rect| {
        let mut fills = page.fills.iter().map(|fill| fill.over);
        fills.any(|fill| lies_in(fill, *map) && lies_in(*map, fill))
    };
    [PLAN[1], AIRWAY[1]]
        .map(on_screen)
        .into_iter()
        .find(is_ground)
}

/// What is drawn on `map` in the colours of the signs.
fn coloured(page: &Ink, map: Rect) -> impl Iterator<Item = &Shape> {
    let shapes = page.fills.iter().chain(&page.strokes);
    shapes.filter(move |shape| {
        [Theme::FOCUS, Theme::MAGENTA, ORANGE].contains(&shape.colour)
            && map.contains(shape.over.centre())
    })
}

/// The parts of the signs on `map`. A plate is wider than they are, and a leg longer.
fn signs(page: &Ink, map: Rect) -> Vec<&Shape> {
    let is_sign = |shape: &&Shape| shape.over.w < 18.0 && shape.over.h < 18.0;
    coloured(page, map).filter(is_sign).collect()
}

/// The plates on `map` with what stands on them: the ground right under some words. That of the
/// letter on the arrow to the north is higher.
fn plates(page: &Ink, map: Rect) -> Vec<(&str, &Shape)> {
    let words = page.words.iter();
    let words = words.filter(|word| map.contains(word.over.centre()));
    let plate = words.filter_map(|word| {
        let under = page.fills.iter().filter(|fill| fill.nth < word.nth);
        let mut plates = under.filter(|fill| fill.over.h < 20.0 && lies_in(word.over, fill.over));
        Some((word.text.as_str(), plates.next_back()?))
    });
    plate.collect()
}

/// A name that lies over a sign seems to belong to it, and the name of that point stands beside
/// nothing (fig. 6-20).
#[test]
fn no_name_covers_the_sign_of_another_point() {
    let mut faults = Vec::new();
    let mut maps = 0;
    for (name, bench) in benches() {
        let page = ink(&bench);
        let Some(map) = map_of(&page) else {
            continue;
        };
        maps += 1;
        let (signs, plates) = (signs(&page, map), plates(&page, map));
        assert!(!signs.is_empty() && !plates.is_empty(), "{name}");
        for (word, plate) in plates {
            let mut under = signs.iter().filter(|sign| sign.nth < plate.nth);
            if under.any(|sign| common(sign.over, plate.over).is_some()) {
                faults.push(format!("{name}: {word}"));
            }
        }
    }
    assert!(maps > 7, "only {maps} pages have a map");
    assert!(faults.is_empty(), "{faults:?}");
}

/// Fig. 6-20 has no names for the points that are close together in the middle of it.
#[test]
fn the_ends_of_an_approach_keep_their_names() {
    let page = ink(&picture::of_approach());
    let words = on_map(&page, AIRWAY[1]);
    for word in ["MALTT", "UYEME"] {
        assert!(words.iter().any(|shown| shown == word), "{word}: {words:?}");
    }
}

/// The plan with nothing on its map but a point in the middle, and with the aircraft.
fn alone(kind: WaypointKind, aircraft: Option<[f32; 2]>) -> Bench {
    let mut bench = of_plan();
    let map = &mut bench.inputs.preview.as_mut().unwrap().map;
    let point = PreviewRow {
        ident: text("ALONE"),
        kind: RowKind::Waypoint(kind),
        fix: None,
        course: None,
        is_arc: false,
        is_active: false,
    };
    map.corners.fill(None);
    map.marks.fill(None);
    map.marks[0] = Some(PreviewMark {
        at: [0.0; 2],
        point,
        is_aside: false,
    });
    map.aircraft = aircraft.map(|at| (at, Direction::new(45.0).ok()));
    bench.unit.step(&bench.inputs, 0.25);
    bench
}

const KINDS: [WaypointKind; 6] = [
    WaypointKind::Airport,
    WaypointKind::Intersection,
    WaypointKind::Vor,
    WaypointKind::Ndb,
    WaypointKind::User,
    WaypointKind::Visual,
];

/// How far a sign reaches is told where it is drawn and where its room is.
#[test]
fn a_sign_stays_in_the_room_that_is_kept_for_it() {
    for kind in KINDS {
        let page = ink(&alone(kind, None));
        let map = on_screen(PLAN[1]);
        let kept = room(map.centre(), kind);
        let parts: Vec<Rect> = coloured(&page, map).map(|part| part.reach).collect();
        assert!(!parts.is_empty(), "{kind:?}");
        for part in &parts {
            assert!(lies_in(*part, kept), "{kind:?} {part:?} {kept:?}");
        }
        // Nor is there much more of it than the sign needs.
        let sides: [fn(&Rect) -> f32; 2] = [|of| of.x, |of| -of.right()];
        for side in sides {
            let drawn = parts.iter().map(side).reduce(f32::min).unwrap();
            assert!(drawn - side(&kept) < 0.3, "{kind:?} {parts:?} {kept:?}");
        }
    }
}

#[test]
fn a_point_keeps_its_name_whatever_its_sign_is() {
    for kind in KINDS {
        let page = ink(&alone(kind, None));
        let name = plates(&page, on_screen(PLAN[1]));
        assert!(matches!(name[..], [("ALONE", _)]), "{kind:?} {name:?}");
    }
}

/// The name goes to another side, and it is there as well when the aircraft is over the point.
#[test]
fn no_name_covers_the_aircraft() {
    let map = on_screen(PLAN[1]);
    let middle = map.centre();
    let [wide, _] = sim3x_navigator::PreviewOf::Plan.window();
    let pixel = wide / PLAN[1].w;
    let mut sides = Vec::new();
    for [east, north] in [[-30.0, 0.0], [30.0, 0.0], [-4.0, 0.0], [3.0, 3.0], [0.0; 2]] {
        let at = [east * pixel, north * pixel];
        let page = ink(&alone(WaypointKind::Intersection, Some(at)));
        let names = plates(&page, map);
        let [("ALONE", plate)] = names[..] else {
            panic!("{names:?} with the aircraft at {east} {north}");
        };
        let body = Rect::centred(sim_glass::pt(middle.x + east, middle.y - north), 20.0, 20.0);
        assert!(common(plate.over, body).is_none(), "{east} {north}");
        sides.push(plate.over.centre().x > middle.x);
    }
    assert!(sides[0] && !sides[1], "the other side of the point");
}
