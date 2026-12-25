//! The measures of the compass and of what stands round it, as the full size figures of the
//! guide show them.

use sim_glass::{Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::NavCommand;
use sim3x_avionics::suite::nav::BearingSource;

use super::super::painted::{Mark, Shape};
use super::{full, layout, layout_of};
use crate::unit::style::PLATE;

/// What darkens the ground beneath the card.
const DARK: Rgba8 = Rgba8::rgba(0, 0, 0, 104);

/// What a part turns with.
#[derive(Debug, Clone, Copy)]
enum With {
    /// It keeps its place on the glass.
    Glass,
    Course,
    Selected,
    Track,
    /// The bearing pointer of this number.
    Bearing(usize),
}

/// Where a part reaches depends on what it shows.
const MOVES: f32 = f32::NAN;

/// A part, the pages of the guide it was measured on, its colour and its shape, and how far
/// it reaches left, up, right and down of the centre of the compass, pixels.
type Part = (&'static str, &'static str, Rgba8, Shape, With, [f32; 4]);

const PARTS: [Part; 22] = [
    (
        "card",
        "48, 66, 68",
        DARK,
        Shape::Disc(134.5),
        With::Glass,
        [0.0; 4],
    ),
    (
        "sector of the turn",
        "74",
        DARK,
        Shape::Filled,
        With::Glass,
        [-64.1, -154.5, 64.1, -122.4],
    ),
    (
        "heading",
        "48",
        Theme::BLACK,
        Shape::Filled,
        With::Glass,
        [-27.0, -176.0, 35.0, -145.5],
    ),
    (
        "selected heading",
        "48, 66",
        Theme::EDGE,
        Shape::Outline,
        With::Glass,
        [-156.5, -166.0, -69.5, -136.0],
    ),
    (
        "selected course",
        "66",
        Theme::EDGE,
        Shape::Outline,
        With::Glass,
        [70.0, -166.0, 157.0, -136.0],
    ),
    (
        "ring",
        "66",
        Theme::WHITE,
        Shape::Ring(75.5),
        With::Glass,
        [0.0; 4],
    ),
    (
        "head of the needle",
        "48, 66",
        Theme::MAGENTA,
        Shape::Filled,
        With::Course,
        [-13.8, -132.0, 13.8, -77.0],
    ),
    (
        "tail of the needle",
        "48, 66",
        Theme::MAGENTA,
        Shape::Filled,
        With::Course,
        [-2.6, 77.0, 2.6, 113.0],
    ),
    (
        "flag",
        "48, 66",
        Theme::MAGENTA,
        Shape::Filled,
        With::Course,
        [-11.3, -43.0, 11.3, -22.0],
    ),
    (
        "full deviation",
        "48, 66",
        Theme::WHITE,
        Shape::Ring(4.2),
        With::Course,
        [61.0, 0.0, 61.0, 0.0],
    ),
    (
        "half deviation",
        "48, 66",
        Theme::WHITE,
        Shape::Ring(4.2),
        With::Course,
        [-30.5, 0.0, -30.5, 0.0],
    ),
    (
        "bug",
        "48, 74",
        Theme::CYAN,
        Shape::Filled,
        With::Selected,
        [-12.0, -142.0, 12.0, -130.5],
    ),
    (
        "track",
        "48, 74",
        Theme::MAGENTA,
        Shape::Filled,
        With::Track,
        [-7.8, -143.5, 7.8, -135.0],
    ),
    (
        "minimums",
        "48",
        Theme::EDGE,
        Shape::Outline,
        With::Glass,
        [157.0, -131.5, 249.0, -80.5],
    ),
    (
        "aircraft",
        "48, 74",
        Theme::WHITE,
        Shape::Filled,
        With::Glass,
        [-17.8, -19.3, 17.8, 18.8],
    ),
    (
        "point of the heading",
        "48",
        Theme::WHITE,
        Shape::Stroke,
        With::Glass,
        [-8.5, -146.0, 8.5, -135.5],
    ),
    (
        "deviation",
        "48, 66",
        Theme::MAGENTA,
        Shape::Filled,
        With::Course,
        [MOVES, -70.0, MOVES, 70.0],
    ),
    (
        "first pointer",
        "48, 66",
        Theme::CYAN,
        Shape::Stroke,
        With::Bearing(0),
        [0.0, -101.0, 0.0, -76.5],
    ),
    (
        "barbs of the first pointer",
        "48, 66",
        Theme::CYAN,
        Shape::Stroke,
        With::Bearing(0),
        [-9.3, -93.0, 9.3, -84.3],
    ),
    (
        "second pointer",
        "48, 66",
        Theme::CYAN,
        Shape::Stroke,
        With::Bearing(1),
        [0.0, -101.0, 0.0, -92.5],
    ),
    (
        "window of the first pointer",
        "48, 66",
        PLATE,
        Shape::Filled,
        With::Glass,
        [-246.5, 121.0, -61.7, 146.0],
    ),
    (
        "window of the second pointer",
        "48, 66",
        PLATE,
        Shape::Filled,
        With::Glass,
        [61.7, 121.0, 246.5, 146.0],
    ),
];

/// How far `mark` reaches from the centre of the compass once it is turned back by `deg`.
fn reach(mark: &Mark, deg: f64) -> [f32; 4] {
    let centre = layout().compass;
    let (sin, cos) = (-deg as f32).to_radians().sin_cos();
    let back = |at: &Point| {
        let (x, y) = (at.x - centre.x, at.y - centre.y);
        pt(x * cos - y * sin, x * sin + y * cos)
    };
    let ends = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    mark.at.iter().map(back).fold(ends, |[l, t, r, b], at| {
        [l.min(at.x), t.min(at.y), r.max(at.x), b.max(at.y)]
    })
}

#[test]
fn the_compass_has_the_measures_of_the_figures() {
    let mut crew = full();
    crew.on_own_plan();
    for (pointer, source) in [(0, BearingSource::Gps), (1, BearingSource::NearestAirport)] {
        let command = NavCommand::Bearing(pointer, source);
        crew.flier.send(Command::Nav(command));
    }
    crew.pass(0.5);
    let suite = &crew.flier.suite;
    let up = suite.sensed.attitude.unwrap().heading_deg.unwrap();
    let painted = crew.painted();
    let mut amiss = Vec::new();
    for (part, page, colour, shape, with, wanted) in PARTS {
        let deg = match with {
            With::Glass => up,
            With::Course => suite.nav.cdi.course().unwrap(),
            With::Selected => suite.selections.heading_deg,
            With::Track => suite.flight.track_deg.unwrap(),
            With::Bearing(pointer) => suite.nav.bearings[pointer].bearing_deg.unwrap(),
        };
        let marks = painted.iter();
        let marks = marks.filter(|mark| mark.shape == shape && mark.colour == colour);
        let found: Vec<_> = marks.map(|mark| reach(mark, deg - up)).collect();
        let fits = |(at, wanted): (&f32, f32)| wanted.is_nan() || (at - wanted).abs() < 0.2;
        let near = |found: &[f32; 4]| found.iter().zip(wanted).all(fits);
        if !found.iter().any(near) {
            amiss.push(format!(
                "{part}, page {page}: {wanted:?} is none of {found:.1?}"
            ));
        }
    }
    assert!(amiss.is_empty(), "{amiss:#?}");
}

/// The left and the right edge of both tapes from the middle, then their top and their foot
/// from the centre of the compass.
type Tapes = [f32; 6];

#[test]
fn the_tapes_stand_where_the_figures_have_them() {
    let crew = full();
    let of = |rect: Rect, from: f32| [rect.x - from, rect.right() - from];
    let figures: [(&str, bool, Tapes); 2] = [
        ("48", true, [-272.0, -174.0, 151.0, 248.0, -476.0, -201.0]),
        (
            "14, 47",
            false,
            [-297.0, -199.0, 200.0, 297.0, -476.0, -201.0],
        ),
    ];
    for (page, split, wanted) in figures {
        let at = layout_of(&crew, split);
        let [a, b] = of(at.airspeed, at.compass.x);
        let [c, d] = of(at.altitude, at.compass.x);
        let heights = [at.airspeed.y, at.airspeed.bottom()].map(|y| y - at.compass.y);
        let found = [a, b, c, d, heights[0], heights[1]];
        assert_eq!(found, wanted, "page {page}");
        assert_eq!(
            [at.altitude.y, at.altitude.h],
            [at.airspeed.y, at.airspeed.h]
        );
        assert_eq!(at.centre.y - at.compass.y, -338.5, "page {page}");
        // The scale of the vertical speed stands at the tape and stays on the pane.
        assert_eq!(at.vertical.x, at.altitude.right());
        assert!(at.vertical.right() <= at.area.right(), "page {page}");
    }
}
