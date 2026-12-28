//! That each pointer of the strip shows its own value and no other.

use sim_glass::{Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::aircraft::Gauge;
use sim3x_avionics::sensed::EngineSensors;

use super::super::crew::Crew;
use super::super::painted::{Mark, Shape};

/// Where the strip begins on the screen.
const TOP: f32 = 60.0;

/// What a value moves.
#[derive(Debug, Clone, Copy)]
enum Pointer {
    /// The needle of the dial whose middle is so far down the strip.
    Needle(f32),
    /// The pointer of the bar lettered so far down it, with this letter in it.
    Bar(f32, &'static str),
}

type Set = fn(&mut EngineSensors, f64);
type Of = fn(&Crew) -> &Gauge;

/// The gauges of the figure from the top on: the name, the pointer, the scale and the value.
const GAUGES: [(&str, Pointer, Of, Set); 10] = [
    (
        "MAN IN",
        Pointer::Needle(79.5),
        |crew| crew.flier.suite.aircraft.engine.manifold.as_ref().unwrap(),
        |engine, value| engine.manifold_inhg = Some(value),
    ),
    (
        "RPM",
        Pointer::Needle(231.0),
        |crew| &crew.flier.suite.aircraft.engine.rpm,
        |engine, value| engine.rpm = Some(value),
    ),
    (
        "FUEL GPH",
        Pointer::Bar(328.5, ""),
        |crew| &crew.flier.suite.aircraft.engine.fuel_flow,
        |engine, value| engine.fuel_flow_gph = Some(value),
    ),
    (
        "OIL PSI",
        Pointer::Bar(380.5, ""),
        |crew| &crew.flier.suite.aircraft.engine.oil_pressure,
        |engine, value| engine.oil_psi = Some(value),
    ),
    (
        "OIL °F",
        Pointer::Bar(432.5, ""),
        |crew| &crew.flier.suite.aircraft.engine.oil_temperature,
        |engine, value| engine.oil_f = Some(value),
    ),
    (
        "CHT °F",
        Pointer::Bar(484.5, "3"),
        |crew| &crew.flier.suite.aircraft.engine.cht,
        |engine, value| engine.cht_f = [None, None, Some(value), None],
    ),
    (
        "EGT °F",
        Pointer::Bar(536.5, "2"),
        |crew| &crew.flier.suite.aircraft.engine.egt,
        |engine, value| engine.egt_f = [None, Some(value), None, None],
    ),
    (
        "FUEL QTY",
        Pointer::Bar(588.5, "L"),
        |crew| &crew.flier.suite.aircraft.engine.fuel,
        |engine, value| engine.fuel_left_gal = Some(value),
    ),
    (
        "FUEL QTY",
        Pointer::Bar(588.5, "R"),
        |crew| &crew.flier.suite.aircraft.engine.fuel,
        |engine, value| engine.fuel_right_gal = Some(value),
    ),
    (
        "VOLTS",
        Pointer::Bar(645.5, ""),
        |crew| &crew.flier.suite.aircraft.engine.volts,
        |engine, value| engine.volts = Some(value),
    ),
];

/// The strip with every value somewhere up its scale, and the one of `greater` a third of the
/// scale further.
fn strip(greater: Option<usize>) -> Crew {
    let mut crew = Crew::aboard();
    for (index, (_, pointer, gauge, set)) in GAUGES.iter().enumerate() {
        // The two pointers of the tanks would meet where both are as full.
        let from = if matches!(pointer, Pointer::Bar(_, "R")) {
            0.5
        } else {
            1.0 / 3.0
        };
        let more = if greater == Some(index) {
            1.0 / 3.0
        } else {
            0.0
        };
        let gauge = gauge(&crew);
        let value = gauge.low + (gauge.high - gauge.low) * (from + more);
        set(&mut crew.flier.suite.sensed.engine, value);
    }
    crew.look();
    crew
}

/// The tips of the pointers on the strip: the middle of their blunt ends. They are red for a
/// moment where the value is one to warn of.
pub(super) fn tips(crew: &Crew) -> Vec<Point> {
    [Theme::WHITE, Theme::RED]
        .map(|colour| tips_in(crew, colour))
        .concat()
}

/// The tips of the pointers that are painted in `colour`.
fn tips_in(crew: &Crew, colour: Rgba8) -> Vec<Point> {
    let strip = Rect::new(0.0, TOP, 158.0, 660.0);
    let mut marks = crew.painted_in(strip, colour);
    let blunt = |mark: &Mark| {
        let [a, b, c, d] = mark.at[..] else {
            return false;
        };
        let long = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y);
        (1.0..4.0).contains(&long(a, d)) && long(b, c) > 8.0 && long(a, b) > 15.0
    };
    marks.retain(|mark| mark.shape == Shape::Filled && blunt(mark));
    let tip = |mark: Mark| {
        let [a, _, _, d] = mark.at[..] else {
            panic!("four corners");
        };
        pt((a.x + d.x) / 2.0, (a.y + d.y) / 2.0)
    };
    marks.into_iter().map(tip).collect()
}

fn same(a: Point, b: Point) -> bool {
    (a.x - b.x).hypot(a.y - b.y) < 0.2
}

/// Degrees clockwise from up at which `tip` stands round the middle of a dial.
fn turned_deg(tip: Point, down: f32) -> f32 {
    let (x, y) = (tip.x - 81.0, tip.y - TOP - down);
    x.atan2(-y).to_degrees()
}

#[test]
fn each_value_moves_its_own_pointer_a_third_of_its_scale_and_no_other() {
    let rest = strip(None);
    let at_rest = tips(&rest);
    assert_eq!(at_rest.len(), GAUGES.len(), "{at_rest:?}");
    for (index, (name, pointer, ..)) in GAUGES.iter().enumerate() {
        let crew = strip(Some(index));
        let after = tips(&crew);
        let moved = |from: &[Point], to: &[Point]| -> Vec<Point> {
            let alone = |at: &&Point| !to.iter().any(|other| same(**at, *other));
            from.iter().filter(alone).copied().collect()
        };
        let (left, come) = (moved(&at_rest, &after), moved(&after, &at_rest));
        let ([from], [to]) = (&left[..], &come[..]) else {
            panic!("{name}: from {left:?} to {come:?}");
        };
        match *pointer {
            Pointer::Needle(down) => {
                let turned = turned_deg(*to, down) - turned_deg(*from, down);
                assert!((turned - 81.0).abs() < 1.0, "{name}: {turned}");
            }
            Pointer::Bar(down, letter) => {
                assert!(
                    (to.x - from.x - 47.0).abs() < 0.2,
                    "{name}: {from:?} {to:?}"
                );
                let below = to.y - TOP - down;
                assert!((15.0..40.0).contains(&below), "{name}: {below}");
                if !letter.is_empty() {
                    let words = crew.words(letter);
                    let inside = |word: &Mark| {
                        let at = word.middle();
                        (at.x - to.x).abs() < 1.0 && (at.y - to.y).abs() < 15.0
                    };
                    assert!(words.iter().any(inside), "{name} {letter}");
                }
            }
        }
    }
}

/// Which of white, yellow and red the pointer of the left tank has with `gallons` in it, over
/// a second and a half.
fn left_tank(gallons: f64) -> Vec<Rgba8> {
    let mut crew = Crew::aboard();
    let x = 12.0 + 141.0 * (gallons / 26.5) as f32;
    let there = |at: &Point| {
        let below = at.y - TOP - 588.5;
        (at.x - x).abs() < 0.5 && (15.0..40.0).contains(&below)
    };
    let all = [Theme::WHITE, Theme::YELLOW, Theme::RED];
    let mut seen = [false; 3];
    for _ in 0..15 {
        crew.pass(0.1);
        let engine = &mut crew.flier.suite.sensed.engine;
        (engine.fuel_left_gal, engine.fuel_right_gal) = (Some(gallons), Some(20.0));
        crew.look();
        for (seen, colour) in seen.iter_mut().zip(all) {
            *seen |= tips_in(&crew, colour).iter().any(there);
        }
    }
    let seen = all.into_iter().zip(seen).filter(|(_, seen)| *seen);
    seen.map(|(colour, _)| colour).collect()
}

/// The two tanks have no figures on the strip, so their pointers tell the range.
#[test]
fn the_pointer_of_a_tank_has_the_colour_of_its_range() {
    assert_eq!(left_tank(12.0), [Theme::WHITE]);
    assert_eq!(left_tank(5.5), [Theme::WHITE]);
    assert_eq!(left_tank(4.5), [Theme::YELLOW]);
    assert_eq!(left_tank(2.0), [Theme::YELLOW]);
    // Too little flashes.
    assert_eq!(left_tank(1.0), [Theme::WHITE, Theme::RED]);
}

/// The names stand beside the scales they belong to.
#[test]
fn each_gauge_has_the_name_the_guide_gives_it() {
    let crew = strip(None);
    for (name, pointer, ..) in GAUGES {
        let down = match pointer {
            Pointer::Needle(down) => down + 21.0,
            Pointer::Bar(down, _) => down,
        };
        let row = Rect::new(0.0, TOP + down - 12.0, 158.0, 24.0);
        let mut words: Vec<(f32, String)> = Vec::new();
        for mark in crew.painted() {
            if let (Shape::Word(word), true) = (&mark.shape, row.contains(mark.middle())) {
                words.push((mark.middle().x, word.clone()));
            }
        }
        words.sort_by(|a, b| a.0.total_cmp(&b.0));
        let told: String = words.into_iter().map(|(_, word)| word).collect();
        let wanted = name.replace(['°', ' '], "");
        assert!(
            told.replace(['°', ' '], "").contains(&wanted),
            "{told} and not {name}"
        );
    }
}
