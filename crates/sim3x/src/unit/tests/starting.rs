//! The start-up page in the half of a page, beside flight instruments that work already.

use sim_glass::{Knob, Rect, Theme};

use sim3x_avionics::aircraft::{StartupExtent, c172s, n642sp};
use sim3x_avionics::command::Command;
use sim3x_avionics::demo::Flier;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::settings::Side;
use sim3x_avionics::suite::updates::DatabaseCommand;

use super::crew::Crew;
use super::databases::{PAGE, card, tell};
use super::ink::Ink;
use super::painted::Shape;
use crate::unit::Key;
use crate::unit::act::{Act, Page, Popup};
use crate::unit::painter::SCREEN;
use crate::unit::screen::panes;

/// As power comes on in an aircraft whose start-up page has a half.
fn beside() -> Crew {
    let mut crew = Crew::at_startup_of(Flier::touring_in(n642sp()));
    crew.pass(0.5);
    crew
}

/// The half that a page has.
fn half(crew: &Crew) -> Rect {
    panes(&crew.flier.suite, true).page.unwrap()
}

/// Where each word within `area` stands, from the top down.
fn words(crew: &Crew, area: Rect) -> Vec<(f32, String)> {
    let marks = crew.painted().into_iter();
    let mut words: Vec<_> = marks
        .filter(|mark| area.contains(mark.at[0]))
        .filter_map(|mark| match &mark.shape {
            Shape::Word(word) => Some((mark.at[0].y, word.clone())),
            _ => None,
        })
        .collect();
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    words
}

fn oil_is_gone(sensed: &mut Sensed) {
    sensed.engine.oil_psi = Some(3.0);
}

#[test]
fn the_strip_the_instruments_and_the_alerts_work_beside_the_start_up_page() {
    let mut crew = beside();
    assert!(crew.unit.state.starting);
    let panes = panes(&crew.flier.suite, true);
    let told = |crew: &Crew, area: Rect, text: &str| {
        words(crew, area).iter().any(|(_, word)| word == text)
    };
    crew.flier.fault = |sensed| sensed.engine.rpm = Some(1_230.0);
    crew.pass(0.5);
    assert!(told(&crew, panes.engine, "1230"));
    crew.flier.fault = |sensed| {
        sensed.engine.rpm = Some(1_450.0);
        oil_is_gone(sensed);
    };
    crew.pass(0.5);
    assert!(told(&crew, panes.engine, "1450"), "the strip follows");
    assert!(
        told(&crew, panes.instruments, "OIL PRESS"),
        "the alerts too"
    );
    let heading = Act::Open(Popup::ModeController);
    assert!(crew.offers(|act| *act == heading));
    assert!(crew.unit.state.starting, "and the page still waits");
}

#[test]
fn the_page_in_its_half_tells_the_databases_and_what_the_crew_acknowledges() {
    let crew = beside();
    let half = half(&crew);
    let words = words(&crew, half);
    let down = |text: &str| {
        let found = words.iter().find(|(_, word)| word.contains(text));
        found.unwrap_or_else(|| panic!("no {text} in {words:?}")).0
    };
    let order = [
        "SIM3X",
        "N642SP",
        "Databases",
        "Demonstration Country",
        "Terrain",
        "All map",
        "For simulation only",
        "Continue",
    ];
    let order = order.map(down);
    assert!(order.is_sorted() && order[0] > half.y, "{order:?}");
    assert!(order[7] < half.bottom());
    // Every line keeps to the half, and what there is to acknowledge is yellow.
    let lines = Ink::of(crew.frame()).words;
    let yellow = lines.iter().filter(|line| line.colour == Theme::YELLOW);
    let yellow: Vec<_> = yellow.map(|line| line.text.as_str()).collect();
    assert!(
        yellow
            .iter()
            .any(|line| line.contains("For simulation only"))
    );
    let beyond = crew
        .unit
        .hits
        .iter()
        .filter(|hit| hit.action == Act::Continue);
    let buttons: Vec<Rect> = beyond.map(|hit| hit.rect).collect();
    assert_eq!(buttons.len(), 1);
    assert!(buttons[0].x > half.x && buttons[0].right() < half.right());
    assert!((buttons[0].centre().x - half.centre().x).abs() < 0.1);
}

/// The button is what the knob is on, which the bar at the foot tells as well. The button that
/// divides the screen comes with the first page.
#[test]
fn the_knob_and_the_button_lead_on_to_the_first_page() {
    let ways: [fn(&mut Crew); 4] = [
        |crew| crew.press(Knob::Right),
        |crew| crew.tap(&Act::Continue),
        |crew| crew.key(Key::DirectTo),
        |crew| crew.unit.pass_startup(),
    ];
    for go in ways {
        let mut crew = beside();
        let (_, foot) = SCREEN.split_bottom(22.0);
        let told = words(&crew, foot);
        assert_eq!(
            told.iter().filter(|(_, word)| word == "Continue").count(),
            1
        );
        assert_eq!(crew.unit.on_knob(), Some(0));
        assert!(!crew.offers(|act| *act == Act::ToggleSplit));
        // There is nothing to turn to.
        for inner in [true, false] {
            crew.turn(Knob::Right, inner, 3);
        }
        assert!(crew.unit.state.starting && crew.unit.state.page == Page::Map);
        go(&mut crew);
        crew.look();
        assert!(!crew.unit.state.starting);
        assert_eq!(
            (crew.unit.state.page, crew.lettered("Continue")),
            (Page::Map, 0)
        );
        assert!(crew.unit.state.popups.is_empty() || crew.unit.state.popups.len() == 1);
        crew.unit.state.popups.clear();
        crew.look();
        assert!(crew.offers(|act| *act == Act::ToggleSplit));
    }
}

#[test]
fn a_window_opens_over_the_waiting_page_and_back_returns_to_it() {
    let mut crew = beside();
    crew.tap(&Act::Open(Popup::Timer));
    assert_eq!(crew.top(), Some(&Popup::Timer));
    let half = half(&crew);
    let keys = crew.unit.focusable().map(|hit| hit.rect);
    let keys: Vec<Rect> = keys.collect();
    assert!(!keys.is_empty() && keys.iter().all(|key| key.x > half.x));
    assert_eq!(crew.unit.on_knob(), None);
    crew.key(Key::Back);
    assert!(crew.unit.state.starting && crew.top().is_none());
    assert_eq!(crew.unit.on_knob(), Some(0));
    // A page that is asked for takes its place.
    crew.tap(&Act::Show(Page::Engine));
    assert!(!crew.unit.state.starting);
    assert_eq!(crew.unit.state.page, Page::Engine);
}

/// BACK answers a warning and does nothing else with that press.
#[test]
fn back_answers_a_warning_before_it_leaves_the_page() {
    let mut crew = beside();
    crew.flier.fault = oil_is_gone;
    crew.pass(0.5);
    let waits = |crew: &Crew| {
        crew.flier
            .suite
            .alerts
            .crew
            .iter()
            .any(|it| !it.acknowledged)
    };
    assert!(waits(&crew));
    crew.key(Key::Back);
    crew.pass(0.1);
    assert!(!waits(&crew) && crew.unit.state.starting);
    crew.key(Key::Back);
    assert!(!crew.unit.state.starting);
}

#[test]
fn the_databases_of_the_card_come_up_in_the_half_as_well() {
    let mut crew = beside();
    tell(&mut crew, DatabaseCommand::Slot(card()));
    assert_eq!(crew.top(), Some(&PAGE));
    let half = half(&crew);
    let keys: Vec<Rect> = crew.unit.focusable().map(|hit| hit.rect).collect();
    assert!(!keys.is_empty() && keys.iter().all(|key| key.x >= half.x));
    let rpm = crew.painted_in(panes(&crew.flier.suite, true).engine, Theme::WHITE);
    assert!(
        rpm.iter()
            .any(|mark| mark.shape == Shape::Word("RPM".to_owned()))
    );
    crew.key(Key::Menu);
    assert_eq!(crew.top(), Some(&PAGE));
    crew.key(Key::Back);
    assert!(crew.unit.state.starting && crew.top().is_none());
    assert!(crew.offers(|act| *act == Act::Continue));
}

#[test]
fn the_page_keeps_to_the_side_of_the_pages() {
    let mut crew = beside();
    let mut display = crew.flier.suite.settings.display;
    display.engine_side = Side::Right;
    let set = sim3x_avionics::command::Setting::Display(display);
    crew.flier.send(Command::Set(set));
    crew.look();
    let place = crew.place(|act| *act == Act::Continue).unwrap();
    assert!(half(&crew).contains(place));
}

/// Where it has the whole screen nothing else is there.
#[test]
fn a_page_with_the_whole_screen_stands_alone() {
    let aircraft = c172s("N12345");
    assert_eq!(aircraft.startup, StartupExtent::Whole);
    let crew = Crew::at_startup_of(Flier::touring_in(aircraft));
    assert_eq!((crew.lettered("RPM"), crew.lettered("Continue")), (0, 1));
    assert!(crew.lettered("ADVISORY ONLY") > 0);
}
