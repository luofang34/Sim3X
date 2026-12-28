//! That the strip has what the aircraft says it has, in its order and its forms.

use sim_glass::{Rect, Theme, pt};

use sim3x_avionics::aircraft::{
    Aircraft, EngineProbes, EngineStrip, EngineValue, ExhaustProbes, StripPart, c172s, n642sp,
};
use sim3x_avionics::demo::Flier;

use super::super::crew::Crew;
use super::super::painted::{Mark, Shape};
use super::shapes::{filled, near, seen};
use crate::unit::painter::SCREEN;
use crate::unit::screen::panes;

/// Where the strip begins on the screen, and where it ends.
const TOP: f32 = 60.0;
const FOOT: f32 = 746.0;
/// Width of the strip with a scale for each tank.
const WIDE: f32 = 214.0;

/// Under way in `aircraft`.
fn aboard(aircraft: Aircraft) -> Crew {
    let mut crew = Crew::aboard();
    crew.flier = Flier::touring_in(aircraft);
    crew.pass(1.0);
    crew
}

/// An aircraft whose strip has `parts`.
fn with(parts: &[StripPart]) -> Aircraft {
    let mut aircraft = c172s("N12345");
    aircraft.strip = EngineStrip(parts.to_vec());
    aircraft
}

/// One like neither of the two aircraft this display is set up for.
fn another() -> Aircraft {
    with(&[
        StripPart::Bar(EngineValue::Volts),
        StripPart::Dial(EngineValue::OilPressure),
        StripPart::Text(EngineValue::Rpm),
        StripPart::Cylinders,
        StripPart::Bar(EngineValue::FuelPressure),
        StripPart::TanksTogether,
        StripPart::Text(EngineValue::Amps),
        StripPart::Bar(EngineValue::ManifoldPressure),
    ])
}

/// What the gauges are called.
const NAMES: [&str; 12] = [
    "MAN IN", "RPM", "FUEL GPH", "FUEL PSI", "OIL PSI", "OIL °F", "CHT °F", "EGT °F", "VOLTS",
    "AMPS", "FUEL QTY", "FUEL GAL",
];

/// The strip on the screen.
fn strip(crew: &Crew) -> Rect {
    panes(&crew.flier.suite, true).engine
}

/// Every word on the strip with its place, from the top down.
fn words(crew: &Crew) -> Vec<(String, Mark)> {
    let area = strip(crew);
    let marks = crew.painted().into_iter();
    let mut words: Vec<_> = marks
        .filter(|mark| area.contains(mark.middle()))
        .filter_map(|mark| match &mark.shape {
            Shape::Word(word) => Some((word.clone(), mark)),
            _ => None,
        })
        .collect();
    words.sort_by(|a, b| a.1.middle().y.total_cmp(&b.1.middle().y));
    words
}

/// The names on the strip that `wanted` has, from the top down.
fn order(crew: &Crew, wanted: &[&str]) -> Vec<String> {
    let words = words(crew).into_iter().map(|(word, _)| word);
    words
        .filter(|word| wanted.contains(&word.as_str()))
        .collect()
}

/// How far down the screen `text` stands on the strip.
fn down(crew: &Crew, text: &str) -> f32 {
    let words = words(crew);
    let found = words.iter().find(|(word, _)| word == text);
    let (_, mark) = found.unwrap_or_else(|| panic!("no {text} among {words:?}"));
    mark.at[0].y
}

#[test]
fn the_parts_stand_in_the_order_the_aircraft_names_them_in() {
    let crew = aboard(another());
    let expected = [
        "VOLTS", "OIL PSI", "RPM", "CHT °F", "EGT °F", "FUEL PSI", "FUEL QTY", "AMPS", "MAN IN",
    ];
    assert_eq!(order(&crew, &NAMES), expected);
    let crew = aboard(n642sp());
    let expected = [
        "RPM", "FUEL GPH", "OIL PSI", "OIL °F", "FUEL GAL", "VOLTS", "AMPS", "CHT °F", "EGT °F",
    ];
    assert_eq!(order(&crew, &NAMES), expected, "no manifold pressure");
}

#[test]
fn every_part_stands_on_the_strip_clear_of_the_next() {
    for aircraft in [c172s("N12345"), n642sp(), another()] {
        let crew = aboard(aircraft);
        let area = strip(&crew);
        assert_eq!((area.y, area.bottom()), (TOP, FOOT));
        let words = words(&crew);
        let lines: Vec<f32> = words.iter().map(|(_, mark)| mark.middle().y).collect();
        assert!(lines.last().is_some_and(|y| y + 7.0 < FOOT), "{lines:?}");
        for pair in lines.windows(2) {
            let down = pair[1] - pair[0];
            assert!(down < 0.5 || down > 9.0, "{down} between {lines:?}");
        }
    }
}

#[test]
fn a_scale_for_each_tank_widens_the_strip_and_the_two_halves_share_the_rest() {
    for (aircraft, wide) in [(c172s("N12345"), 158.0), (n642sp(), WIDE)] {
        let crew = aboard(aircraft);
        let panes = panes(&crew.flier.suite, true);
        let page = panes.page.unwrap();
        assert_eq!(panes.engine.w, wide);
        assert_eq!(panes.instruments.w, (SCREEN.w - wide) / 2.0);
        assert_eq!(page.w, panes.instruments.w);
        assert_eq!((panes.instruments.x, page.right()), (wide, SCREEN.w));
    }
}

/// The scales on the strip that stand on a white line at their foot: its left, its right and
/// how far down the strip it is.
fn scales(crew: &Crew) -> Vec<[f32; 3]> {
    let area = strip(crew);
    let white = filled(crew, area, Theme::WHITE).into_iter();
    let lines = white
        .filter(|[left, top, right, foot]| right - left > 60.0 && (foot - top - 1.4).abs() < 0.05);
    let mut lines: Vec<_> = lines
        .map(|[left, top, right, _]| [left, right, top - TOP])
        .collect();
    lines.sort_by(|a, b| a[2].total_cmp(&b[2]).then(a[0].total_cmp(&b[0])));
    lines
}

#[test]
fn the_tanks_stand_side_by_side_with_their_figures_at_the_outer_ends() {
    let mut crew = aboard(n642sp());
    let engine = &mut crew.flier.suite.sensed.engine;
    (engine.fuel_left_gal, engine.fuel_right_gal) = (Some(19.0), Some(12.0));
    crew.look();
    let halves: Vec<_> = scales(&crew)
        .into_iter()
        .filter(|[left, right, _]| right - left < 100.0)
        .collect();
    let [[a, b, down], [c, d, other]] = halves[..] else {
        panic!("{halves:?}")
    };
    assert_eq!(([a, b, c, d], down), ([15.0, 96.0, 116.0, 197.0], other));
    let words = words(&crew);
    let at = |text: &str| {
        let (_, mark) = words.iter().find(|(word, _)| word == text).unwrap();
        mark.at[0]
    };
    let (left, right) = (at("19"), at("12"));
    assert_eq!((left.x, right.x, left.y), (17.0, 195.0, right.y));
    // Each pointer stands on its own scale, as far along it as its tank is full.
    for (letter, from, gallons) in [("L", 15.0, 19.0), ("R", 116.0, 12.0)] {
        let x = from + 81.0 * gallons / 26.5;
        assert!((at(letter).x - x).abs() < 0.1, "{letter}");
    }
}

#[test]
fn every_cylinder_has_a_column_for_its_exhaust_and_a_bar_for_its_head() {
    let mut crew = aboard(n642sp());
    let engine = &mut crew.flier.suite.sensed.engine;
    engine.cht_f = [300.0, 340.0, 320.0, 310.0].map(Some);
    engine.egt_f = [1_300.0, 1_150.0, 1_450.0, 1_200.0].map(Some);
    crew.look();
    let box_ = Rect::new(15.0, down(&crew, "CHT °F") + 11.5, 182.0, 83.0);
    assert!(down(&crew, "EGT °F") > box_.bottom());
    // The hottest of each is lettered.
    for hottest in ["340", "1450"] {
        assert!(words(&crew).iter().any(|(word, _)| word == hottest));
    }
    let part = |v: f32, [low, high]: [f32; 2]| box_.bottom() - 83.0 * (v - low) / (high - low);
    let bars = filled(&crew, box_, Theme::WHITE);
    let cylinders = [
        (300.0, 1_300.0),
        (340.0, 1_150.0),
        (320.0, 1_450.0),
        (310.0, 1_200.0),
    ];
    for (index, (cht, egt)) in cylinders.into_iter().enumerate() {
        let middle = 55.0 + 39.0 * index as f32;
        let y = part(cht, [100.0, 500.0]);
        let bar = [middle - 15.0, y - 2.0, middle + 15.0, y + 2.0];
        assert!(bars.iter().any(|mark| near(*mark, bar, 0.1)), "{index}");
        // The column is as wide as the guide's and ends where its exhaust is.
        let top = part(egt, [1_000.0, 1_600.0]);
        let green = |x: f32, y: f32| seen(&crew, pt(x, y)) == Some(Theme::GREEN);
        assert!(green(middle, top + 4.0) || (y - top - 4.0).abs() < 4.0);
        assert!(green(middle, box_.bottom() - 4.0));
        assert!(!green(middle, top - 1.5), "{index} ends at {egt}");
        assert!(seen(&crew, pt(middle + 11.5, box_.bottom() - 4.0)) != Some(Theme::GREEN));
    }
}

#[test]
fn fewer_probes_have_fewer_columns() {
    let columns = |heads, exhaust| {
        let mut aircraft = n642sp();
        aircraft.engine.probes = EngineProbes::new(heads, exhaust).unwrap();
        let crew = aboard(aircraft);
        let at = words(&crew);
        let named = |name: &str| at.iter().any(|(word, _)| word == name);
        let crossed = crew.painted().iter().any(|mark| {
            mark.colour == Theme::RED && mark.shape == Shape::Stroke && mark.middle().x < WIDE
        });
        ([named("CHT °F"), named("EGT °F"), named("TIT °F")], crossed)
    };
    let two = columns(2, ExhaustProbes::Cylinders(2));
    assert_eq!(two.0, [true, true, false]);
    let turbine = columns(4, ExhaustProbes::TurbineInlet);
    assert_eq!(turbine.0, [true, false, true]);
    let none = columns(0, ExhaustProbes::Cylinders(0));
    assert_eq!(none.0, [false; 3]);
}

#[test]
fn a_part_with_a_figure_alone_has_no_scale_and_takes_less_room() {
    let crew = aboard(with(&[
        StripPart::Bar(EngineValue::FuelFlow),
        StripPart::Text(EngineValue::OilPressure),
        StripPart::Text(EngineValue::Volts),
        StripPart::Bar(EngineValue::Amps),
    ]));
    assert_eq!(scales(&crew).len(), 2);
    let words = words(&crew);
    let [flow, oil, volts] = ["FUEL GPH", "OIL PSI", "VOLTS"].map(|name| down(&crew, name));
    assert!(oil - flow > 50.0);
    assert_eq!(volts - oil, 30.0);
    // What flows into the battery has its sign.
    assert!(words.iter().any(|(word, _)| word == "+6"));
    assert!(words.iter().any(|(word, _)| word == "28.1"));
}

/// The page of the engine tells the power, which is worked out from the manifold pressure.
#[test]
fn an_engine_without_manifold_pressure_tells_no_power() {
    use crate::unit::act::Page;
    let power = |aircraft: Aircraft| {
        let mut crew = aboard(aircraft);
        crew.unit.state.show(Page::Engine);
        crew.look();
        assert_eq!(crew.lettered("Fuel Used"), 1);
        crew.lettered("Power")
    };
    assert_eq!((power(c172s("N12345")), power(n642sp())), (1, 0));
}
