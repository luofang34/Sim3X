//! The shapes of the gauges, on the strip as the installation's own figure measures them and
//! on the engine page.

use sim_glass::{Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::command::Command;
use sim3x_avionics::suite::engine::EngineCommand;

use super::super::crew::Crew;
use super::super::instruments::full;
use super::super::painted::{Mark, Shape};
use super::{exhaust, on_page};
use crate::unit::act::Act;
use crate::unit::eis::PEAK;

/// Where the strip begins on the screen. How far down it the gauges stand is measured in the
/// figure of page 14, from the line beneath the bar at the top.
const TOP: f32 = 60.0;

/// Left, top, right and foot of what a mark covers.
fn reach(mark: &Mark) -> [f32; 4] {
    let of = |pick: fn(&Point) -> f32, better: fn(f32, f32) -> f32| {
        mark.at.iter().map(pick).reduce(better).unwrap()
    };
    [
        of(|at| at.x, f32::min),
        of(|at| at.y, f32::min),
        of(|at| at.x, f32::max),
        of(|at| at.y, f32::max),
    ]
}

/// The filled shapes of one colour that reach over no more than `area`.
pub(super) fn filled(crew: &Crew, area: Rect, colour: Rgba8) -> Vec<[f32; 4]> {
    let marks = crew.painted().into_iter();
    let filled = marks.filter(|mark| mark.colour == colour && mark.shape == Shape::Filled);
    let reached = filled.map(|mark| reach(&mark));
    reached
        .filter(|[left, top, right, foot]| {
            *left >= area.x && *right <= area.right() && *top >= area.y && *foot <= area.bottom()
        })
        .collect()
}

pub(super) fn near(a: [f32; 4], b: [f32; 4], within: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= within)
}

/// The colour that is seen at `place`.
pub(super) fn seen(crew: &Crew, place: Point) -> Option<Rgba8> {
    let marks = crew.painted().into_iter().rev();
    let mut over = marks.filter(|mark| mark.shape == Shape::Filled && mark.covers(place));
    over.next().map(|mark| mark.colour)
}

/// The strip beside a page and beside the flight instruments alone.
fn both_views() -> [Crew; 2] {
    [Crew::aboard(), full()]
}

#[test]
fn the_dials_are_a_white_ring_as_large_as_the_guide_shows_it() {
    for crew in both_views() {
        for middle in [79.5, 231.0] {
            let area = Rect::new(10.0, TOP + middle - 71.0, 142.0, 142.0);
            let rings = filled(&crew, area, Theme::WHITE);
            let wanted = |ring: &&[f32; 4]| (ring[1] - (TOP + middle - 69.5)).abs() < 0.2;
            let ring = rings.iter().find(wanted).unwrap();
            assert!((ring[0] - 11.5).abs() < 0.2, "left {ring:?}");
            assert!((ring[2] - 150.5).abs() < 0.2, "right {ring:?}");
        }
    }
}

#[test]
fn the_bars_are_as_wide_and_as_high_as_the_guide_shows_them() {
    for crew in both_views() {
        // The first is lettered 328.5 px down, and its band begins 18.5 px beneath that.
        let top = TOP + 328.5 + 18.5;
        let area = Rect::new(10.0, top - 6.0, 146.0, 20.0);
        let white = filled(&crew, area, Theme::WHITE);
        for (what, place) in [
            ("foot", [12.0, top + 9.0, 153.0, top + 10.4]),
            ("left end", [11.3, top - 2.6, 12.7, top + 10.4]),
            ("right end", [152.3, top - 2.6, 153.7, top + 10.4]),
        ] {
            let found = white.iter().any(|mark| near(*mark, place, 0.1));
            assert!(found, "{what}: {white:?}");
        }
        // Two values point at the bar of the tanks, which has no line at its foot.
        let top = TOP + 588.5 + 24.0;
        let area = Rect::new(10.0, top - 10.0, 146.0, 30.0);
        let white = filled(&crew, area, Theme::WHITE);
        let end = [11.3, top - 7.5, 12.7, top + 16.5];
        assert!(white.iter().any(|mark| near(*mark, end, 0.1)), "{white:?}");
        let foot = |mark: &&[f32; 4]| mark[2] - mark[0] > 100.0 && mark[1] > top + 8.0;
        assert_eq!(white.iter().find(foot), None);
    }
}

#[test]
fn a_range_that_is_neither_good_nor_bad_shows_the_line_of_its_scale_alone() {
    let crew = Crew::aboard();
    let row = |y: f32| TOP + y + 18.5 + 4.5;
    let along = |part: f32| 12.0 + 141.0 * part;
    // Below 100 degrees of oil, below 200 of a head and at every exhaust temperature.
    let bare = [
        (0.8, row(328.5)),
        (0.08, row(432.5)),
        (0.12, row(484.5)),
        (0.3, row(536.5)),
    ];
    let ground = seen(&crew, pt(5.0, TOP + 300.0)).unwrap();
    for (part, y) in bare {
        let colour = seen(&crew, pt(along(part), y));
        assert_eq!(colour, Some(ground), "{part} at {y}");
    }
    let green = seen(&crew, pt(along(0.3), row(328.5)));
    assert_eq!(green, Some(Theme::GREEN));
    // The green of the tachometer begins at 2,100, right of the top of its ring.
    let left = Rect::new(10.0, TOP + 231.0 - 70.0, 71.0, 140.0);
    assert!(filled(&crew, left, Theme::GREEN).is_empty());
}

#[test]
fn an_upright_scale_has_a_mark_at_each_end_and_its_pointers_meet_on_it() {
    let crew = on_page(0);
    let page = Rect::new(1000.0, 100.0, 280.0, 500.0);
    let white = filled(&crew, page, Theme::WHITE);
    let ends = white.iter().filter(|mark| {
        let high = mark[3] - mark[1];
        (high - 1.4).abs() < 0.05
    });
    let wide: Vec<f32> = ends.map(|mark| mark[2] - mark[0]).collect();
    let of = |size: f32| wide.iter().filter(|w| (**w - size).abs() < 0.05).count();
    // The tanks have two values; the pressure, the volts and the amperes have one, and the
    // amperes a mark where none flow.
    assert_eq!((of(24.0), of(13.0), of(17.0)), (2, 6, 1), "{wide:?}");
    let names = [crew.words("L"), crew.words("R")].concat();
    let on_page = names.iter().filter(|word| page.contains(word.at[0]));
    let across: Vec<f32> = on_page.map(|word| word.at[0].x).collect();
    let [left, right] = across[..] else {
        panic!("{across:?}")
    };
    // Each letter stands 11.5 px from the tip of its pointer.
    assert!((right - left - 23.0).abs() < 0.1, "{across:?}");
}

#[test]
fn the_first_to_peak_stands_in_a_box_clear_of_the_words_beside_it() {
    let mut crew = on_page(0);
    crew.tap(&Act::Send(Command::Engine(EngineCommand::LeanAssist(true))));
    crew.pass(1.0);
    crew.flier.fault = |sensed| exhaust(sensed, [1_440.0, 1_470.0, 1_455.0, 1_430.0]);
    crew.pass(4.0);
    crew.flier.fault = |sensed| exhaust(sensed, [1_410.0, 1_470.0, 1_455.0, 1_430.0]);
    crew.pass(4.0);
    let page = Rect::new(720.0, 100.0, 300.0, 500.0);
    let boxes = filled(&crew, page, PEAK).into_iter();
    let tall = |mark: &[f32; 4]| mark[3] - mark[1];
    let found: Vec<[f32; 4]> = boxes
        .filter(|mark| (tall(mark) - 16.5).abs() < 0.1)
        .collect();
    let [first] = found[..] else {
        panic!("{found:?}")
    };
    let word = crew.words("LEAN")[0].at[0];
    assert!((word.y - (first[1] + first[3]) / 2.0).abs() < 0.1);
    // The word is 41 px long.
    assert!(first[0] > word.x + 45.0, "{word:?} {first:?}");
}
