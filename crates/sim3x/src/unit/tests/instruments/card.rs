//! What the compass is drawn with: its marks, its needles and the words that stand on it.

use sim_glass::{Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::{NavCommand, Select};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::suite::fms::{PlanCommand, PlanSource};
use sim3x_avionics::suite::nav::BearingSource;
use sim3x_avionics::suite::settings::GMeterView;

use super::super::painted::{Mark, Shape};
use super::{Crew, card, full, layout, set_up};

const GREY: Rgba8 = Rgba8::rgb(192, 192, 192);

/// How far `at` lies from the centre of the compass, and in which direction, degrees
/// clockwise from up.
fn place(at: Point) -> [f32; 2] {
    let (x, y) = (at.x - layout().compass.x, layout().compass.y - at.y);
    [x.hypot(y), x.atan2(y).to_degrees().rem_euclid(360.0)]
}

/// The marks of `colour` that lie along a radius: the direction of each, and from where to
/// where it reaches.
fn radial(crew: &Crew, colour: Rgba8) -> Vec<(f32, [f32; 2])> {
    let around = Rect::centred(layout().compass, 330.0, 330.0);
    let mut marks = crew.painted_in(around, colour);
    marks.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 4);
    let middle = |a: Point, b: Point| place(pt((a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
    let ends = marks.iter().map(|mark| {
        let ([inner, _], [outer, deg]) = (
            middle(mark.at[0], mark.at[3]),
            middle(mark.at[1], mark.at[2]),
        );
        (deg, [inner, outer])
    });
    ends.collect()
}

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.1
}

/// The lengths are those of the guide's figures of the compass at full size.
#[test]
fn the_rounder_a_direction_the_longer_its_mark() {
    let crew = full();
    let up = crew.flier.heading() as f32;
    let marks = radial(&crew, GREY);
    let on_card = marks.iter().filter(|(_, [_, outer])| near(*outer, 131.5));
    let mut found = [0; 3];
    for (deg, [inner, outer]) in on_card {
        let direction = (deg + up).rem_euclid(360.0);
        let step = (direction / 5.0).round();
        assert!((direction - step * 5.0).abs() < 0.1, "{direction}");
        let (kind, long) = match step as u32 {
            step if step % 6 == 0 => (0, 21.5),
            step if step % 2 == 0 => (1, 12.0),
            _ => (2, 5.0),
        };
        found[kind] += 1;
        assert!(near(outer - inner, long), "{direction}: {inner} to {outer}");
    }
    assert_eq!(found, [12, 24, 36]);
}

#[test]
fn the_glass_is_marked_each_forty_five_degrees_but_at_its_top_and_foot() {
    let mut marks = radial(&full(), Theme::WHITE);
    marks.retain(|(_, [inner, _])| *inner > 140.0);
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let directions: Vec<_> = marks.iter().map(|(deg, _)| deg.round()).collect();
    assert_eq!(directions, [45.0, 90.0, 135.0, 225.0, 270.0, 315.0]);
}

/// Where in `painted` the word `text` stands on the card.
fn word(painted: &[Mark], text: &str) -> usize {
    let on_card = |mark: &Mark| card().contains(mark.middle());
    let found = painted
        .iter()
        .position(|mark| mark.shape == Shape::Word(text.to_owned()) && on_card(mark));
    found.unwrap_or_else(|| panic!("no {text} on the card"))
}

/// Whether each letter of the word at `at` has a black one beneath it, on the same line.
fn edged(painted: &[Mark], at: usize, text: &str) -> bool {
    let beneath = painted[..at].iter().rev().zip(text.chars().rev());
    let mut letters = beneath.map(|(mark, letter)| {
        mark.shape == Shape::Word(letter.to_string())
            && mark.colour == Theme::BLACK
            && near(mark.at[0].y, painted[at].at[0].y)
    });
    letters.all(|black| black)
}

#[test]
fn the_words_on_the_card_have_an_edge_and_no_plate_and_lie_under_the_needle() {
    let mut crew = full();
    let look = |crew: &Crew, words: &[&str]| {
        let painted = crew.painted();
        let head = painted.iter().position(|mark| {
            mark.shape == Shape::Filled && mark.colour == Theme::MAGENTA && mark.at.len() == 7
        });
        for text in words {
            let at = word(&painted, text);
            assert!(edged(&painted, at, text), "{text}");
            assert!(Some(at) < head, "{text} hides the needle");
            let place = painted[at].middle();
            let on_plate = painted[..at].iter().any(|mark| {
                mark.shape == Shape::Filled
                    && mark.covers(place)
                    && card().contains(mark.at[0])
                    && mark.at.iter().all(|corner| card().contains(*corner))
            });
            assert!(!on_plate, "{text}");
        }
    };
    look(&crew, &["GPS", "TERM"]);
    crew.flier
        .send(Command::Plan(PlanCommand::Source(PlanSource::Internal)));
    crew.pass(0.5);
    look(&crew, &["GPS", "INT", "VFR", "1.25", "NM"]);
}

/// The guide says that the ring keeps the two apart.
#[test]
fn the_ring_divides_the_bearing_pointers_from_the_deviation_bar() {
    let mut crew = full();
    for (pointer, source) in [(0, BearingSource::Gps), (1, BearingSource::NearestAirport)] {
        let command = NavCommand::Bearing(pointer, source);
        crew.flier.send(Command::Nav(command));
    }
    crew.pass(0.5);
    let ring = crew
        .painted()
        .into_iter()
        .find_map(|mark| match mark.shape {
            Shape::Ring(radius) if mark.colour == Theme::WHITE && radius > 70.0 => Some(radius),
            _ => None,
        });
    let ring = ring.unwrap();
    let pointers = crew.painted_in(card(), Theme::CYAN);
    let lines = pointers.iter().filter(|mark| mark.shape == Shape::Stroke);
    let corners: Vec<_> = lines
        .flat_map(|mark| &mark.at)
        .map(|at| place(*at))
        .collect();
    assert!(!corners.is_empty() && corners.iter().all(|[far, _]| *far > ring));
    let needle = crew.painted_in(card(), Theme::MAGENTA);
    let bar = needle.iter().filter(|mark| {
        let within = mark.at.iter().all(|at| place(*at)[0] < ring);
        mark.shape == Shape::Filled && mark.at.len() == 4 && within
    });
    // The bar, and the flag beside it.
    assert_eq!(bar.count(), 2);
}

#[test]
fn the_pointer_of_the_heading_fits_into_the_notch_of_the_bug() {
    let mut crew = full();
    let heading = crew.flier.heading();
    crew.flier.send(Command::Select(Select::Heading(heading)));
    crew.pass(0.2);
    let compass = layout().compass;
    let above = Rect::centred(pt(compass.x, compass.y - 137.0), 40.0, 20.0);
    let bug = crew.painted_in(above, Theme::CYAN);
    let bug = bug.iter().find(|mark| mark.shape == Shape::Filled).unwrap();
    let edge = bug.at.iter().map(|at| at.y).fold(f32::MAX, f32::min);
    let notch = bug.at.iter().find(|at| (at.x - compass.x).abs() < 1.0);
    let pointer = crew.painted_in(above, Theme::WHITE);
    let pointer = pointer.iter().find(|mark| mark.at.len() == 3).unwrap();
    let tip = pointer.at.iter().map(|at| at.y).fold(0.0, f32::max);
    let notch = notch.unwrap().y;
    assert!(notch > edge + 5.0, "it opens outward");
    assert!((notch - tip).abs() < 1.0, "{notch} {tip}");
}

/// What a finger can set stands in a frame, what only tells something does not.
#[test]
fn a_plate_beside_the_compass_has_a_frame_while_a_finger_can_set_it() {
    let framed = |crew: &Crew, x: f32, y: f32| {
        let at = pt(layout().compass.x + x, layout().compass.y + y);
        let painted = crew.painted();
        painted.iter().any(|mark| {
            mark.shape == Shape::Outline && mark.colour == Theme::EDGE && mark.covers(at)
        })
    };
    let mut crew = full();
    let [heading, course] = [(-113.0, -151.0), (113.0, -151.0)];
    let [wind, minimums] = [(-203.0, -107.0), (203.0, -107.0)];
    let look = |crew: &Crew| [heading, course, wind, minimums].map(|(x, y)| framed(crew, x, y));
    // The external navigator steers, and a course is held at its own controls.
    assert_eq!(look(&crew), [true, false, false, true]);
    crew.on_own_plan();
    assert_eq!(look(&crew), [true, true, false, true]);
    // Without a plan there is no course to set.
    let mut crew = full();
    crew.flier = Flier::at(270.0, 20.0, 90.0);
    crew.on_own_plan();
    crew.pass(0.5);
    assert_eq!(look(&crew), [true, false, false, true]);
}

/// As on the dial of the guide: level flight points left, and each fifth of a g is marked.
#[test]
fn the_accelerometer_is_as_large_as_the_card_and_level_flight_points_left() {
    let mut crew = full();
    set_up(&mut crew, |pfd| pfd.g_meter = GMeterView::On);
    let painted = crew.painted();
    let dial = painted.iter().find_map(|mark| match mark.shape {
        Shape::Disc(radius) if mark.at[0] == layout().compass => Some(radius),
        _ => None,
    });
    assert_eq!(dial, Some(134.5));
    let mut marks = radial(&crew, Theme::WHITE);
    marks.retain(|(_, [_, outer])| near(*outer, 133.5));
    let long = |[inner, outer]: [f32; 2]| outer - inner > 20.0;
    let mut whole: Vec<_> = marks.iter().filter(|mark| long(mark.1)).collect();
    whole.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!((marks.len(), whole.len()), (31, 7));
    let figure = |text: &str| place(painted[word(&painted, text)].middle())[1];
    assert!(near(figure("1"), 270.0), "{}", figure("1"));
    // The ends of the scale are as far apart as two figures: seven parts of a circle.
    for (text, steps) in [("0", -1.0), ("2", 1.0), ("4", 3.0), ("-2", -3.0)] {
        let deg = (270.0_f32 + steps * 360.0 / 7.0).rem_euclid(360.0);
        assert!(near(figure(text), deg), "{text}: {}", figure(text));
        assert!(whole.iter().any(|mark| near(mark.0, deg)), "{text}");
    }
}
