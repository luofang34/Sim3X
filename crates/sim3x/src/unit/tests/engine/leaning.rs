//! What lean assist shows of the cylinders, on the page and on the strip.

use sim_glass::{Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::command::Command;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::engine::EngineCommand;

use super::super::crew::Crew;
use super::super::painted::{Mark, Shape};
use super::pointers::tips;
use super::shapes::seen;
use super::{exhaust, on_page};
use crate::unit::act::Act;
use crate::unit::eis::PEAK;

type Fault = fn(&mut Sensed);

/// The strip, as wide as it is beside a page.
const STRIP: Rect = Rect::new(0.0, 60.0, 158.0, 660.0);

/// The four cylinders peak one after the other, the second first and the first last: the
/// temperatures, and what is told of each.
const STAGES: [(Fault, [&str; 4]); 5] = [
    (
        |sensed| exhaust(sensed, [1_450.0, 1_480.0, 1_460.0, 1_440.0]),
        ["1450", "1480", "1460", "1440"],
    ),
    (
        |sensed| exhaust(sensed, [1_450.0, 1_471.0, 1_460.0, 1_440.0]),
        ["1450", "-9", "1460", "1440"],
    ),
    (
        |sensed| exhaust(sensed, [1_450.0, 1_468.0, 1_449.0, 1_440.0]),
        ["1450", "-12", "-11", "1440"],
    ),
    (
        |sensed| exhaust(sensed, [1_450.0, 1_460.0, 1_440.0, 1_425.0]),
        ["1450", "-20", "-20", "-15"],
    ),
    (
        |sensed| exhaust(sensed, [1_432.0, 1_450.0, 1_430.0, 1_415.0]),
        ["-18", "-30", "-30", "-25"],
    ),
];

/// With lean assist begun at 1,400 degrees everywhere.
fn leaned() -> Crew {
    let mut crew = on_page(0);
    crew.flier.fault = |sensed| exhaust(sensed, [1_400.0; 4]);
    crew.pass(0.3);
    let begins = |act: &Act| *act == Act::Send(Command::Engine(EngineCommand::LeanAssist(true)));
    assert!(crew.is_called(begins, "Lean Assist"));
    crew.tap_on(begins);
    crew.pass(0.3);
    crew
}

/// The words in a row beneath the columns, from the left on.
fn row(crew: &Crew) -> Vec<(String, Mark)> {
    let foot = crew.words("LEAN")[0].at[0];
    let mut words: Vec<(String, Mark)> = Vec::new();
    for mark in crew.painted() {
        let Shape::Word(text) = &mark.shape else {
            continue;
        };
        let at = mark.middle();
        if (at.y - foot.y).abs() < 1.0 && at.x > foot.x + 30.0 && text != "EGT" {
            words.push((text.to_string(), mark));
        }
    }
    words.sort_by(|(_, a), (_, b)| a.middle().x.total_cmp(&b.middle().x));
    words
}

/// The box round `at`: solid or hollow.
fn box_round(crew: &Crew, at: Point) -> Option<Shape> {
    let mut boxes = crew.painted_in(Rect::centred(at, 60.0, 20.0), PEAK);
    boxes.retain(|mark| mark.at.len() == 4 && (mark.middle().x - at.x).abs() < 3.0);
    boxes.first().map(|mark| mark.shape.clone())
}

fn is_green(colour: Rgba8) -> bool {
    colour.g > colour.r.saturating_add(60) && colour.g > colour.b.saturating_add(60)
}

/// Page 90: a column turns from green to blue as its cylinder peaks and the white figure
/// beneath it to the blue difference. The first to peak has a solid box, the last a hollow
/// one, and the temperature of the peak stands in gray over the column.
#[test]
fn columns_and_figures_turn_blue_as_the_cylinders_peak() {
    let mut crew = leaned();
    for (stage, (fault, told)) in STAGES.into_iter().enumerate() {
        crew.flier.fault = fault;
        crew.pass(0.3);
        let row = row(&crew);
        let texts: Vec<&str> = row.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(texts, told, "{stage}");
        for (index, (text, word)) in row.iter().enumerate() {
            let at = word.middle();
            let peaked = text.starts_with('-');
            let column = seen(&crew, pt(at.x, at.y - 34.0)).unwrap();
            assert_eq!(column == PEAK, peaked, "{stage} {index}: {column:?}");
            assert_eq!(is_green(column), !peaked, "{stage} {index}: {column:?}");
            // The second cylinder is the first to peak, and the first one the last.
            let boxed = box_round(&crew, at);
            let (colour, wanted) = match (peaked, index) {
                (false, _) => (Theme::WHITE, None),
                (true, 1) => (Theme::BLACK, Some(true)),
                (true, 0) => (PEAK, Some(false)),
                (true, _) => (PEAK, None),
            };
            assert_eq!(word.colour, colour, "{stage} {index}");
            let solid = boxed.map(|shape| shape == Shape::Filled);
            assert_eq!(solid, wanted, "{stage} {index}");
        }
    }
    for (index, peak) in ["1450", "1480", "1460", "1440"].into_iter().enumerate() {
        let column = row(&crew)[index].1.middle().x;
        let mut words = crew.words(peak);
        words.retain(|word| (word.middle().x - column).abs() < 1.0);
        let [word] = &words[..] else {
            panic!("{peak}: {words:?}");
        };
        let gray = word.colour;
        let spread = gray.r.abs_diff(gray.b).max(gray.r.abs_diff(gray.g));
        assert!(gray.r < 200 && spread < 20, "{gray:?}");
        assert_eq!(seen(&crew, word.middle()).map(is_green), Some(false));
    }
}

/// Page 90: a second touch of the same button ends it.
#[test]
fn a_second_touch_ends_lean_assist() {
    let mut crew = leaned();
    for (fault, _) in STAGES {
        crew.flier.fault = fault;
        crew.pass(0.3);
    }
    let lit = |crew: &Crew| {
        let button = crew.words("Lean Assist")[0].middle();
        let lamp = Rect::centred(pt(button.x, button.y + 20.0), 110.0, 24.0);
        !crew.painted_in(lamp, Theme::LAMP[1]).is_empty()
    };
    assert!(lit(&crew));
    let button = crew.words("Lean Assist")[0].middle();
    crew.finger(&[button]);
    crew.pass(0.3);
    assert!(!lit(&crew));
    assert!(crew.words("LEAN").is_empty() && crew.words("-30").is_empty());
    assert!(
        crew.words("1450")
            .iter()
            .any(|word| word.colour == Theme::WHITE)
    );
    let strip = crew.painted_in(STRIP, PEAK);
    assert!(strip.is_empty(), "{strip:?}");
}

/// The tips of the hollow pointers on the strip, from the top on.
fn hollow(crew: &Crew) -> Vec<Point> {
    let mut marks = crew.painted_in(STRIP, PEAK);
    marks.retain(|mark| {
        // The sign of the difference beside the name is as small as the letters.
        mark.shape == Shape::Outline && mark.at[1].y < mark.at[0].y - 12.0
    });
    let mut tips: Vec<Point> = marks.iter().map(|mark| mark.at[0]).collect();
    tips.sort_by(|a, b| a.y.total_cmp(&b.y));
    tips
}

/// Page 93: on the strip the cylinder nearest to its own peak, with its number, how far it is
/// from there in cyan in place of the temperature, and hollow pointers at that peak and at
/// the fuel flow of the first one.
#[test]
fn the_strip_shows_the_nearest_cylinder_and_where_its_peak_was() {
    let mut crew = leaned();
    let white = |crew: &Crew, down: f32| {
        let mut tips = tips(crew);
        tips.retain(|tip| (15.0..40.0).contains(&(tip.y - STRIP.y - down)));
        assert_eq!(tips.len(), 1, "{tips:?}");
        tips[0]
    };
    let (flow, exhaust_row) = (331.5, 539.5);
    // The hottest is shown until one has peaked: the second, at 1,480 and 10.8 gallons.
    crew.flier.fault = |sensed| {
        exhaust(sensed, [1_450.0, 1_480.0, 1_460.0, 1_440.0]);
        sensed.engine.fuel_flow_gph = Some(10.8);
    };
    crew.pass(0.3);
    let at_peak = [white(&crew, flow), white(&crew, exhaust_row)];
    assert!(hollow(&crew).is_empty());
    crew.flier.fault = |sensed| {
        exhaust(sensed, [1_450.0, 1_471.0, 1_460.0, 1_440.0]);
        sensed.engine.fuel_flow_gph = Some(10.8);
    };
    crew.pass(0.3);
    crew.flier.fault = |sensed| {
        exhaust(sensed, [1_450.0, 1_425.0, 1_460.0, 1_440.0]);
        sensed.engine.fuel_flow_gph = Some(8.2);
    };
    crew.pass(0.3);
    let hollow = hollow(&crew);
    assert_eq!(hollow.len(), 2, "{hollow:?}");
    for (index, tip) in hollow.iter().enumerate() {
        assert!((tip.x - at_peak[index].x).abs() < 0.2, "{index}");
    }
    let now = [white(&crew, flow), white(&crew, exhaust_row)];
    assert!(now[0].x < at_peak[0].x - 15.0 && now[1].x < at_peak[1].x - 10.0);
    // The figure and the name are in cyan, and the number is that of the second.
    let row = Rect::new(STRIP.x, STRIP.y + exhaust_row - 12.0, STRIP.w, 60.0);
    let on_strip = |text: &str| {
        let mut words = crew.words(text);
        words.retain(|word| row.contains(word.at[0]));
        words
    };
    assert_eq!(on_strip("-55")[0].colour, PEAK);
    assert_eq!(on_strip("EGT °F")[0].colour, PEAK);
    assert_eq!(on_strip("2").len(), 1);
    const { assert!(PEAK.b > PEAK.r + 40 && PEAK.g > PEAK.r + 40, "cyan") };
}
