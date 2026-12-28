//! The colours of the ranges of the engine's gauges, and of their values in them.

use sim_glass::{Point, Rect, Rgba8, Theme, polar, pt};

use sim3x_avionics::aircraft::{c172s, n642sp};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::sensed::Sensed;

use super::super::crew::Crew;
use super::super::painted::Shape;
use super::on_page;
use super::shapes::seen;
use crate::unit::screen::panes;
use crate::unit::style::BAR;

type Fault = fn(&mut Sensed);

/// How far down the name of a bar stands, the values at both ends of its scale, and values with
/// the colour that belongs there.
type Bar = (f32, [f32; 2], &'static [(f32, Rgba8)]);

/// The scale of a bar on the strip: from 12 to 153 px, its bands 18.5 to 27.5 px beneath its
/// name, which stands so far down the screen.
const fn place(name_y: f32) -> (f32, f32) {
    (60.0 + name_y + 23.0, 141.0)
}

/// Page 88: green is normal, yellow a caution and red a warning. The limits are those of the
/// handbook of the aircraft and of its engine.
#[test]
fn each_range_has_its_colour() {
    let mut crew = Crew::aboard();
    // Every pointer at the left end, away from the ranges that are looked at.
    crew.flier.fault = |sensed| {
        let engine = &mut sensed.engine;
        engine.oil_psi = Some(0.0);
        engine.oil_f = Some(75.0);
        engine.cht_f = [Some(100.0), None, None, None];
        engine.volts = Some(20.0);
        engine.rpm = Some(0.0);
    };
    crew.pass(0.3);
    let bars: [Bar; 4] = [
        (
            380.5,
            [0.0, 120.0],
            &[
                (17.0, Theme::RED),
                (35.0, Theme::YELLOW),
                (52.0, Theme::GREEN),
                (88.0, Theme::GREEN),
                (100.0, Theme::YELLOW),
                (117.0, Theme::RED),
            ],
        ),
        (
            432.5,
            [75.0, 250.0],
            &[
                (102.0, Theme::GREEN),
                (243.0, Theme::GREEN),
                (247.0, Theme::RED),
            ],
        ),
        (
            484.5,
            [100.0, 500.0],
            &[
                (205.0, Theme::GREEN),
                (430.0, Theme::GREEN),
                (440.0, Theme::YELLOW),
                (485.0, Theme::YELLOW),
                (495.0, Theme::RED),
            ],
        ),
        (
            645.5,
            [20.0, 33.0],
            &[
                (24.2, Theme::RED),
                (25.0, Theme::YELLOW),
                (28.0, Theme::GREEN),
                (30.0, Theme::YELLOW),
                (32.5, Theme::RED),
            ],
        ),
    ];
    for (name_y, [low, high], ranges) in bars {
        let (y, wide) = place(name_y);
        for (value, colour) in ranges {
            let x = 12.0 + wide * (value - low) / (high - low);
            assert_eq!(seen(&crew, pt(x, y)), Some(*colour), "{value} at {name_y}");
        }
    }
    // The dial of the tachometer goes from 145 degrees left of the top over 243 to 3,000.
    for (rpm, colour) in [
        (2_150.0, Theme::GREEN),
        (2_650.0, Theme::GREEN),
        (2_750.0, Theme::RED),
        (2_950.0, Theme::RED),
    ] {
        let angle = (-145.0 + 243.0 * rpm / 3_000.0_f32).to_radians();
        let middle = pt(81.0, 60.0 + 231.0);
        // The bands are nine pixels wide within the ring, whose radius is 69.5.
        let at = polar(middle, 63.5, angle);
        assert_eq!(seen(&crew, at), Some(colour), "{rpm}");
    }
}

/// The colours in which `text` is seen within `area` over a second and a half, and whether
/// it goes away in between.
fn looks(crew: &mut Crew, area: Rect, text: &str) -> (Vec<Rgba8>, bool) {
    let (mut colours, mut gone) = (Vec::new(), false);
    for _ in 0..15 {
        crew.pass(0.1);
        let mut words = crew.words(text);
        words.retain(|word| area.contains(word.at[0]));
        gone |= words.is_empty();
        colours.extend(words.iter().map(|word| word.colour));
    }
    colours.dedup();
    (colours, gone)
}

/// Page 88: a caution stands in yellow, and a warning flashes in red. So on the page of the
/// engine, and on the strip with the plate beneath the letters.
#[test]
fn a_value_has_the_colour_of_its_range_and_only_a_warning_flashes() {
    let strip = Rect::new(0.0, 60.0, 160.0, 660.0);
    let page = Rect::new(660.0, 60.0, 620.0, 560.0);
    let cases: [(Fault, Rect, &str, Rgba8); 10] = [
        (|s| s.engine.oil_psi = Some(71.0), strip, "71", Theme::WHITE),
        (
            |s| s.engine.cht_f[1] = Some(411.0),
            page,
            "411",
            Theme::WHITE,
        ),
        (
            |s| s.engine.cht_f[1] = Some(461.0),
            page,
            "461",
            Theme::YELLOW,
        ),
        (|s| s.engine.cht_f[1] = Some(494.0), page, "494", Theme::RED),
        (|s| s.engine.volts = Some(26.1), page, "26.1", Theme::YELLOW),
        (|s| s.engine.amps = Some(-12.0), page, "-12", Theme::YELLOW),
        // Which way the current goes is told by its sign.
        (|s| s.engine.amps = Some(8.0), page, "+8", Theme::WHITE),
        (|s| s.engine.amps = Some(-3.0), page, "-3", Theme::WHITE),
        (|s| s.engine.amps = Some(-0.3), page, "0", Theme::WHITE),
        (|s| s.engine.fuel_psi = Some(11.0), page, "11.0", Theme::RED),
    ];
    for (fault, area, text, colour) in cases {
        let mut crew = on_page(0);
        crew.flier.fault = fault;
        crew.pass(0.5);
        let (colours, gone) = looks(&mut crew, area, text);
        assert_eq!(colours, [colour], "{text}");
        assert_eq!(gone, colour == Theme::RED, "{text}");
    }
}

/// The colour of a plate, if there is one, and that of the letters on it.
type Lettering = (Option<Rgba8>, Rgba8);

/// The colours in which the plate at `at` and the letters of `text` on the strip are seen over
/// a second and a half, each pair once, and whether the letters go away in between.
fn plates(crew: &mut Crew, at: Point, text: &str) -> (Vec<Lettering>, bool) {
    let strip = panes(&crew.flier.suite, true).engine;
    let (mut pairs, mut gone) = (Vec::new(), false);
    for _ in 0..15 {
        crew.pass(0.1);
        let mut words = crew.words(text);
        words.retain(|word| strip.contains(word.at[0]));
        gone |= words.is_empty();
        let plate = seen(crew, at).filter(|colour| *colour != BAR);
        pairs.extend(words.iter().map(|word| (plate, word.colour)));
    }
    pairs.sort_by_key(|(plate, _)| plate.is_none());
    pairs.dedup();
    (pairs, gone)
}

/// 190-01115-01, the figures of section 31.4.18: a gauge of the strip that is in yellow or in
/// red has its name and its figure in black on a plate of that colour. So has every form of
/// gauge in every aircraft.
#[test]
fn the_name_and_the_figure_of_a_gauge_out_of_its_range_are_black_on_its_colour() {
    let yellow = [(Some(Theme::YELLOW), Theme::BLACK)];
    let red = [(Some(Theme::RED), Theme::BLACK), (None, Theme::WHITE)];
    let plain = [(None, Theme::WHITE)];
    let cases: [(Fault, [&str; 2], &[Lettering]); 9] = [
        (|s| s.engine.oil_psi = Some(71.0), ["OIL PSI", "71"], &plain),
        (
            |s| s.engine.oil_psi = Some(41.0),
            ["OIL PSI", "41"],
            &yellow,
        ),
        (|s| s.engine.oil_psi = Some(16.0), ["OIL PSI", "16"], &red),
        (|s| s.engine.oil_f = Some(248.0), ["OIL °F", "248"], &red),
        (|s| s.engine.rpm = Some(2_740.0), ["RPM", "2740"], &red),
        (
            |s| s.engine.cht_f[1] = Some(461.0),
            ["CHT °F", "461"],
            &yellow,
        ),
        (|s| s.engine.cht_f[1] = Some(494.0), ["CHT °F", "494"], &red),
        // The right tank, whose figure stands on the strip of the second aircraft alone.
        (
            |s| s.engine.fuel_right_gal = Some(4.0),
            ["FUEL GAL", "4"],
            &yellow,
        ),
        (
            |s| s.engine.fuel_right_gal = Some(0.0),
            ["FUEL GAL", "0"],
            &red,
        ),
    ];
    for (aircraft, tanks) in [(c172s("N12345"), "FUEL QTY"), (n642sp(), "FUEL GAL")] {
        for (fault, [name, figure], expected) in &cases {
            let is_tanks = *name == "FUEL GAL";
            let name = if is_tanks { tanks } else { *name };
            let figure = (tanks == "FUEL GAL" || !is_tanks).then_some(*figure);
            let mut crew = Crew::aboard();
            crew.flier = Flier::touring_in(aircraft.clone());
            crew.flier.fault = *fault;
            crew.pass(0.5);
            for text in [Some(name), figure].into_iter().flatten() {
                let strip = panes(&crew.flier.suite, true).engine;
                let word = crew.words(text);
                let word = word.iter().find(|word| strip.contains(word.at[0]));
                let at = word.unwrap_or_else(|| panic!("no {text}")).at[0];
                // Above the letters of the line, between its two ends.
                let at = pt(at.x.clamp(20.0, strip.w - 20.0), at.y - 7.5);
                let (seen, gone) = plates(&mut crew, at, text);
                assert_eq!((&seen[..], gone), (*expected, false), "{name}: {text}");
            }
        }
    }
}

/// The plate ends with its letters: what stands above and beneath a gauge keeps its ground.
#[test]
fn a_plate_covers_nothing_but_its_own_letters() {
    for aircraft in [c172s("N12345"), n642sp()] {
        let mut crew = Crew::aboard();
        crew.flier = Flier::touring_in(aircraft);
        crew.flier.fault = |sensed| {
            let engine = &mut sensed.engine;
            engine.oil_psi = Some(41.0);
            engine.cht_f[1] = Some(461.0);
            engine.fuel_left_gal = Some(4.0);
            engine.amps = Some(-12.0);
        };
        crew.pass(0.5);
        let strip = panes(&crew.flier.suite, true).engine;
        let marks = crew.painted();
        let plates = marks.iter().enumerate().filter(|(_, mark)| {
            let high = mark.at.iter().map(|at| at.y);
            let high = high.clone().fold(f32::MIN, f32::max) - high.fold(f32::MAX, f32::min);
            let plate = mark.shape == Shape::Filled && mark.colour == Theme::YELLOW;
            plate && high == 18.0 && strip.contains(mark.middle())
        });
        let plates: Vec<_> = plates.collect();
        assert!(plates.len() >= 3, "{}", plates.len());
        for (index, plate) in plates {
            assert!(plate.at.iter().all(|at| strip.contains(*at)));
            let covered = marks[..index]
                .iter()
                .filter(|mark| strip.contains(mark.middle()) && plate.covers(mark.middle()));
            let covered: Vec<_> = covered.map(|mark| &mark.shape).collect();
            assert!(covered.is_empty(), "{covered:?}");
        }
    }
}
