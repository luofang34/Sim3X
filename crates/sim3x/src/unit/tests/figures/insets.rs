//! Where the windows beside the compass have what they show. The figures of the guide with one
//! (pp. 10 and 14) are small: the measures are those of the maker's pictures of the display.

use sim_glass::{Rect, Theme, pt};

use sim3x_avionics::command::Command;
use sim3x_avionics::suite::fms::PlanCommand;
use sim3x_avionics::suite::settings::Inset;

use super::super::crew::Crew;
use super::super::ink::{Ink, Word};
use super::super::painted::Shape;
use super::{assert_near, from};
use crate::unit::Key;
use crate::unit::act::Act;

/// The windows at the left and the right of the compass.
const WINDOWS: [Rect; 2] = [
    Rect::new(166.0, 471.0, 299.0, 269.0),
    Rect::new(973.0, 471.0, 299.0, 269.0),
];

fn beside_the_compass(insets: [Inset; 2]) -> Crew {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    crew.flier.suite.settings.pfd.insets = insets;
    crew.pass(0.2);
    crew
}

fn words(crew: &Crew, window: Rect) -> Vec<Word> {
    let ink = Ink::of(crew.frame());
    ink.words_in(window).cloned().collect()
}

#[test]
fn the_windows_are_framed_beside_the_compass() {
    let crew = beside_the_compass([Inset::FlightPlan, Inset::NearestAirports]);
    for window in WINDOWS {
        let around = Rect::new(
            window.x - 2.0,
            window.y - 2.0,
            window.w + 4.0,
            window.h + 4.0,
        );
        let marks = crew.painted_in(around, Theme::FRAME).into_iter();
        let frames: Vec<_> = marks.filter(|mark| mark.shape == Shape::Outline).collect();
        let [frame] = &frames[..] else {
            panic!("{frames:?}");
        };
        let xs = || frame.at.iter().map(|corner| corner.x);
        let ys = || frame.at.iter().map(|corner| corner.y);
        let (left, top) = (xs().fold(f32::MAX, f32::min), ys().fold(f32::MAX, f32::min));
        let (right, foot) = (xs().fold(0.0, f32::max), ys().fold(0.0, f32::max));
        let line = Rect::new(left, top, right - left, foot - top);
        assert_near("frame", from(window, line), [1.2, 1.2, 296.5, 266.5]);
    }
}

/// The leg that is flown leads from a point without figures to one in its own colour, and the
/// course to a point stands over its distance.
#[test]
fn the_plan_shows_the_point_that_was_left_and_those_ahead() {
    let mut crew = beside_the_compass([Inset::FlightPlan, Inset::Off]);
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: Some("ALPHA".to_owned()),
        activate: false,
    };
    crew.flier.send(Command::Plan(load));
    crew.flier.send(Command::Plan(PlanCommand::ActivateLeg(2)));
    crew.pass(0.2);
    let [window, _] = WINDOWS;
    let words = words(&crew, window);
    let at = |text: &str| {
        let found = words.iter().find(|word| word.text == text);
        found.unwrap_or_else(|| panic!("{text} in {words:?}"))
    };
    let y = |word: &Word| word.at.y - window.y;
    assert!((y(at("DTK / DIST")) - 16.0).abs() < 1.0);
    assert!((y(at("Active Flight Plan")) - 16.0).abs() < 1.0);
    let points = crew.flier.suite.fms.plan.points().collect::<Vec<_>>();
    let names: Vec<_> = points[1..5].iter().map(|p| p.ident.as_str()).collect();
    for (row, name) in names.into_iter().enumerate() {
        let word = at(name);
        let place = [word.at.x - window.x, y(word)];
        let figure = [64.5, 58.8 * (row as f32 + 1.0) - 1.5];
        let near = |axis: usize| (place[axis] - figure[axis]).abs() < 2.0;
        assert!(near(0) && near(1), "{name} at {place:?}, not {figure:?}");
        let flown = row == 1;
        let colour = if flown { Theme::MAGENTA } else { Theme::CYAN };
        assert_eq!(word.colour, colour, "{name}");
        let right = Rect::new(window.x + 200.0, word.at.y - 26.0, 92.0, 52.0);
        let figures: Vec<_> = words
            .iter()
            .filter(|word| right.contains(word.at))
            .collect();
        let [course, nm] = [-12.0, 12.0].map(|down| {
            let of_line = |word: &&&Word| (word.at.y - at(name).at.y - down).abs() < 1.0;
            *figures.iter().find(of_line).unwrap()
        });
        assert_eq!([course.text == "___", nm.text == "__._"], [row == 0; 2]);
        let colour = if flown { Theme::MAGENTA } else { Theme::WHITE };
        assert_eq!([course.colour, nm.colour], [colour; 2], "{name}");
    }
    let left = Rect::new(window.x + 10.0, window.y + 40.0, 24.0, 100.0);
    let bracket = crew.painted_in(left, Theme::MAGENTA);
    assert_eq!(bracket.len(), 2, "the leg and its arrow: {bracket:?}");
}

/// The keys of the range stand in the lower left, beside the rings of the traffic.
#[test]
fn the_keys_of_a_small_map_stand_in_its_lower_left() {
    let crew = beside_the_compass([Inset::Map, Inset::Traffic]);
    for (index, window) in WINDOWS.into_iter().enumerate() {
        let key = |steps| {
            let wanted = Act::ZoomInset(index, steps);
            let mut hits = crew.unit.hits.iter();
            hits.find(|hit| hit.action == wanted).unwrap().rect
        };
        for (steps, y) in [(-1, 175.0), (1, 236.0)] {
            let at = key(steps).centre();
            let place = [at.x - window.x, at.y - window.y];
            let near = (place[0] - 29.4).abs() < 2.5 && (place[1] - y).abs() < 2.5;
            assert!(near, "{place:?} of {index}");
        }
    }
    let [_, window] = WINDOWS;
    let fills = Ink::of(crew.frame()).fills;
    let quarters = fills.iter().filter(|fill| {
        window.contains(fill.at) && fill.colour == Theme::WHITE && fill.over.w == 7.0
    });
    let quarters: Vec<_> = quarters.collect();
    assert_eq!(quarters.len(), 8, "of both rings");
    let keys = window.x + 60.0;
    assert!(
        quarters.iter().all(|mark| mark.over.x > keys),
        "{quarters:?}"
    );
    let ends = [pt(window.x, window.y), pt(window.right(), window.bottom())];
    let within = |at: Rect| at.y > ends[0].y + 28.0 && at.right() < ends[1].x;
    assert!(quarters.iter().all(|mark| within(mark.over)));
}

/// Pages 10 and 14: what is received of the traffic is told in the upper right corner of the
/// map, as on the page of the map.
#[test]
fn a_small_map_tells_in_its_corner_what_is_received_of_the_traffic() {
    let crew = beside_the_compass([Inset::Map, Inset::Off]);
    let [window, _] = WINDOWS;
    let corner = Rect::new(window.right() - 32.0, window.y, 32.0, 60.0);
    let marks = crew.painted_in(corner, Theme::YELLOW);
    let aircraft = marks.iter().find_map(|mark| match mark.shape {
        Shape::Disc(radius) => Some((radius, mark.at[0])),
        _ => None,
    });
    let (radius, at) = aircraft.unwrap();
    assert_eq!(radius, 6.5);
    let place = [window.right() - at.x, at.y - window.y];
    assert!(
        (place[0] - 20.0).abs() < 2.0 && (place[1] - 17.5).abs() < 2.0,
        "{place:?}"
    );
}
