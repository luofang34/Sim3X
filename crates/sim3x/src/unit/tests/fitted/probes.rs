//! Engines whose temperatures are measured in fewer places, or before a turbine.

use sim_glass::{Rect, Theme, pt};

use sim3x_avionics::aircraft::{EngineProbes, ExhaustProbes};
use sim3x_avionics::command::Command;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::engine::EngineCommand;

use super::super::crew::Crew;
use super::super::instruments::{STRIP, layout};
use super::super::lettering::covered;
use super::super::painted::{Mark, Shape};
use super::aboard;
use crate::unit::Key;
use crate::unit::act::{Act, Page, Popup};
use crate::unit::eis::PEAK;

/// Where the page beside the instruments begins.
const PAGE: f32 = 720.0;

/// Beside the page of an engine with these probes.
pub(in crate::unit::tests) fn measured(heads: u8, exhaust: ExhaustProbes) -> Crew {
    let probes = EngineProbes::new(heads, exhaust).unwrap();
    let mut crew = aboard(|aircraft| aircraft.engine.probes = probes);
    crew.unit.state.show(Page::Engine);
    crew.look();
    crew
}

fn exhaust(sensed: &mut Sensed, egt_f: [f64; 4]) {
    sensed.engine.egt_f = egt_f.map(Some);
}

/// The same leaned until every exhaust has peaked, the second cylinder's first.
pub(in crate::unit::tests) fn leaned(heads: u8, probes: ExhaustProbes) -> Crew {
    let mut crew = measured(heads, probes);
    crew.tap(&Act::Send(lean_assist()));
    crew.pass(2.0);
    crew.flier.fault = |sensed| exhaust(sensed, [1_440.0, 1_470.0, 1_455.0, 1_430.0]);
    crew.pass(4.0);
    crew.flier.fault = |sensed| exhaust(sensed, [1_440.0, 1_450.0, 1_455.0, 1_430.0]);
    crew.pass(1.0);
    crew.flier.fault = |sensed| exhaust(sensed, [1_418.0, 1_429.0, 1_400.0, 1_400.0]);
    crew.pass(4.0);
    crew
}

const fn lean_assist() -> Command {
    Command::Engine(EngineCommand::LeanAssist(true))
}

/// The hollow pointers on the page, from the left.
fn hollow(crew: &Crew) -> Vec<Mark> {
    let mut marks = crew.painted();
    marks.retain(|mark| {
        let upright = (mark.at.len() == 4).then(|| mark.at[1].x == mark.at[2].x);
        mark.shape == Shape::Outline && mark.colour == PEAK && upright == Some(true)
    });
    marks.sort_by(|a, b| a.middle().x.total_cmp(&b.middle().x));
    marks
}

/// The solid pointer at the same side of the scale as `hollow`.
fn solid(crew: &Crew, hollow: &Mark) -> Mark {
    let across = |mark: &Mark| [mark.at[0].x, mark.at[1].x];
    let pointer = |mark: &&Mark| {
        mark.shape == Shape::Filled && mark.colour == Theme::WHITE && mark.at.len() == 4
    };
    let painted = crew.painted();
    let found = painted
        .iter()
        .filter(pointer)
        .find(|mark| across(mark) == across(hollow));
    found.unwrap().clone()
}

/// How many Fahrenheit a pixel of the exhaust's gauge is, by the pointer of `now_f` and the
/// hollow one of `peak_f`.
fn per_pixel(crew: &Crew, hollow: &Mark, [now_f, peak_f]: [f64; 2]) -> f64 {
    let below = solid(crew, hollow).at[0].y - hollow.at[0].y;
    (peak_f - now_f) / f64::from(below)
}

#[test]
fn two_cylinders_have_a_pointer_and_a_peak_each() {
    let crew = leaned(2, ExhaustProbes::Cylinders(2));
    // The nearer to its peak is on the strip too.
    assert_eq!((crew.lettered("-22"), crew.lettered("-41")), (2, 1));
    let hollow = hollow(&crew);
    assert_eq!(hollow.len(), 2);
    let [first, second] = [[1_418.0, 1_440.0], [1_429.0, 1_470.0]];
    let scale = per_pixel(&crew, &hollow[0], first);
    assert!(scale > 0.0 && (per_pixel(&crew, &hollow[1], second) - scale).abs() < 0.01);
    let numbers = ["1", "2"].map(|number| {
        let words = crew.words(number);
        let within = |mark: &Mark, word: &Mark| mark.covers(word.middle());
        let in_pointers = words
            .iter()
            .filter(|word| hollow.iter().any(|mark| within(&solid(&crew, mark), word)));
        in_pointers.count()
    });
    assert_eq!(numbers, [1, 1]);
}

#[test]
fn unequal_probes_have_one_pointer_and_the_first_peak() {
    let crew = leaned(4, ExhaustProbes::Cylinders(3));
    // The first cylinder is nearest to its peak; the second peaked first.
    assert_eq!(crew.lettered("-22"), 2);
    let hollow = hollow(&crew);
    assert_eq!(hollow.len(), 1);
    let both = leaned(2, ExhaustProbes::Cylinders(2));
    let scale = per_pixel(&both, &self::hollow(&both)[0], [1_418.0, 1_440.0]);
    let off = per_pixel(&crew, &hollow[0], [1_418.0, 1_470.0]) - scale;
    assert!(off.abs() < 0.01, "{off}");
    let without = measured(4, ExhaustProbes::Cylinders(3));
    assert_eq!(self::hollow(&without).len(), 0);
    assert_eq!(without.lettered("EGT °F"), 2);
}

#[test]
fn before_a_turbine_there_is_one_temperature_without_a_number() {
    let mut crew = leaned(4, ExhaustProbes::TurbineInlet);
    assert_eq!((crew.lettered("TIT °F"), crew.lettered("EGT °F")), (2, 0));
    assert_eq!((crew.lettered("-22"), hollow(&crew).len()), (2, 1));
    crew.open(Popup::LeanAssist);
    assert_eq!(crew.lettered("TIT has peaked"), 1);
    assert_eq!(crew.lettered("Cylinder"), 0);
}

#[test]
fn an_engine_without_these_probes_has_no_gauges_of_them() {
    let mut crew = measured(0, ExhaustProbes::Cylinders(0));
    assert_eq!((crew.lettered("CHT"), crew.lettered("EGT")), (0, 0));
    assert_eq!(crew.lettered("Temperature"), 0);
    assert!(!crew.offers(|act| *act == Act::Send(lean_assist())));
    crew.key(Key::Menu);
    assert_eq!(crew.lettered("Lean Assist"), 0);
    let strip = pt(STRIP / 2.0, 500.0);
    let crossed = |mark: &Mark| mark.colour == Theme::RED && mark.covers(strip);
    assert!(!crew.painted().iter().any(crossed), "nothing is missing");
}

#[test]
fn the_figures_stand_apart() {
    let kinds = [
        (4, ExhaustProbes::Cylinders(3)),
        (4, ExhaustProbes::Cylinders(2)),
        (3, ExhaustProbes::Cylinders(3)),
        (2, ExhaustProbes::Cylinders(2)),
        (4, ExhaustProbes::TurbineInlet),
        (0, ExhaustProbes::Cylinders(2)),
    ];
    for (heads, exhausts) in kinds {
        let crew = measured(heads, exhausts);
        let engine = &crew.flier.suite.sensed.engine;
        let shown = engine.cht_f.iter().chain(&engine.egt_f).flatten();
        let shown: Vec<String> = shown.map(|value| format!("{value:.0}")).collect();
        let page = covered(crew.frame()).into_iter();
        let page = page.filter(|(word, over)| over.x > PAGE && shown.contains(word));
        let mut page: Vec<Rect> = page.map(|(_, over)| over).collect();
        page.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert!(page.len() >= usize::from(heads.max(1)), "{exhausts:?}");
        for pair in page.windows(2) {
            let below = pair[1].y - pair[0].bottom();
            let gap = pair[1].x - pair[0].right();
            assert!(gap > 3.0 || below > 3.0, "{heads} {exhausts:?} {gap}");
        }
    }
}

/// Not even where the simulator tells of an angle.
#[test]
fn without_a_probe_there_is_no_gauge_of_the_angle_of_attack() {
    for fitted in [true, false] {
        let mut crew = aboard(|aircraft| aircraft.fitted.incidence_probe = fitted);
        crew.hold(Key::Back);
        crew.flier.fault = |sensed| sensed.air.as_mut().unwrap().aoa = Some(0.95);
        crew.pass(1.0);
        let at = pt(layout().centre.x - 81.0, layout().centre.y - 25.0);
        let gauge = Rect::centred(at, 38.0, 97.0);
        let shows = |colour| !crew.painted_in(gauge, colour).is_empty();
        assert_eq!([Theme::GREEN, Theme::YELLOW].map(shows), [fitted; 2]);
    }
}
