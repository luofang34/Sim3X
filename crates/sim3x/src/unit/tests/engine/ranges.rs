//! The colours of the ranges of the engine's gauges, and of their values in them.

use sim_glass::{Rect, Rgba8, Theme, polar, pt};

use sim3x_avionics::sensed::Sensed;

use super::super::crew::Crew;
use super::on_page;
use super::shapes::seen;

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

/// Page 88: a caution stands in yellow, and a warning flashes in red. So on the strip as on
/// the page of the engine.
#[test]
fn a_value_has_the_colour_of_its_range_and_only_a_warning_flashes() {
    let strip = Rect::new(0.0, 60.0, 160.0, 660.0);
    let page = Rect::new(660.0, 60.0, 620.0, 560.0);
    let cases: [(Fault, Rect, &str, Rgba8); 11] = [
        (|s| s.engine.oil_psi = Some(71.0), strip, "71", Theme::WHITE),
        (
            |s| s.engine.oil_psi = Some(41.0),
            strip,
            "41",
            Theme::YELLOW,
        ),
        (|s| s.engine.oil_psi = Some(16.0), strip, "16", Theme::RED),
        (|s| s.engine.oil_f = Some(248.0), strip, "248", Theme::RED),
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
        (
            |s| s.engine.cht_f[1] = Some(494.0),
            strip,
            "494",
            Theme::RED,
        ),
        (|s| s.engine.volts = Some(26.1), page, "26.1", Theme::YELLOW),
        (|s| s.engine.amps = Some(-12.0), page, "-12", Theme::YELLOW),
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
