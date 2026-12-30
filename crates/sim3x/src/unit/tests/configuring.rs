//! The configuration mode, and the empty aircraft that is weighed in it.

use sim_glass::{Knob, Theme};

use sim3x_avionics::aircraft::{c172s, n642sp};
use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::suite::configuration::ConfigurationCommand;
use sim3x_avionics::suite::load::Balance;

use super::crew::Crew;
use crate::unit::Key;
use crate::unit::act::{Act, Entry, NumberFor, Popup, Tool};

const PAGE: Popup = Popup::Tool(Tool::WeightConfiguration);

fn number(what: NumberFor) -> Act {
    Act::Enter(Entry::Number(what))
}

/// With the mode on the screen: its key was held on the start-up page of `flier`.
fn in_the_mode(flier: Flier) -> Crew {
    let mut crew = Crew::at_startup_of(flier);
    crew.hold(Key::Menu);
    crew
}

fn at_the_page() -> Crew {
    let mut crew = in_the_mode(Flier::touring_in(n642sp()));
    crew.tap(&Act::Open(PAGE));
    crew
}

fn type_in(crew: &mut Crew, what: NumberFor, typed: &str) {
    crew.tap(&number(what));
    crew.enter(typed);
}

/// Asks to save and answers the question with yes.
fn save(crew: &mut Crew) {
    let asks = |act: &Act| matches!(act, Act::Open(Popup::Confirm { .. }));
    crew.tap_on(asks);
    assert_eq!(
        crew.lettered("Reboot Display And Return"),
        1,
        "it asks first"
    );
    crew.tap_on(|act| matches!(act, Act::All(_)));
}

fn is_in_the_mode(crew: &Crew) -> bool {
    let shown = crew.flier.suite.status.display.configuration().is_some();
    assert_eq!(shown, crew.lettered("Configuration Mode") == 1);
    shown
}

fn in_force(crew: &Crew) -> Balance {
    let suite = &crew.flier.suite;
    suite.load.empty_aircraft(&suite.aircraft.mass)
}

/// 190-01115-01 Rev. BA, sec. 31.2.
#[test]
fn the_menu_key_held_as_the_display_starts_leads_to_the_mode() {
    for aircraft in [n642sp(), c172s("N12345")] {
        let crew = in_the_mode(Flier::touring_in(aircraft));
        assert!(is_in_the_mode(&crew));
        for name in ["Magnetometer", "ARINC 429", "Data Log", "& Balance"] {
            assert_eq!(crew.lettered(name), 1, "{name}");
        }
        // Nothing of the flight is left on it.
        for word in ["GPS", "Continue", "RPM", "KTST", "XPDR"] {
            let there = usize::from(word == "GPS");
            assert_eq!(crew.lettered(word), there, "{word}");
        }
        assert!(crew.frame().maps().next().is_none());
    }
}

/// The start of a display that lost its own supply is dark.
#[test]
fn the_key_is_heard_while_the_display_is_dark_too() {
    let mut crew = Crew::aboard();
    crew.flier.send(Command::RestartDisplay);
    crew.pass(12.0);
    crew.key(Key::Menu);
    crew.pass(1.0);
    crew.hold(Key::Menu);
    assert!(!is_in_the_mode(&crew), "it has not started yet");
    crew.pass(20.0);
    assert!(is_in_the_mode(&crew));
}

#[test]
fn a_key_that_is_only_pressed_and_one_held_in_flight_do_not_lead_there() {
    let mut crew = Crew::at_startup();
    crew.key(Key::Menu);
    crew.pass(0.5);
    assert!(!is_in_the_mode(&crew));
    let mut crew = Crew::aboard();
    crew.hold(Key::Menu);
    crew.pass(0.5);
    assert!(!is_in_the_mode(&crew));
}

#[test]
fn only_what_can_be_set_up_can_be_opened() {
    let mut crew = in_the_mode(Flier::touring());
    let offered = |crew: &Crew| {
        let acts = crew.unit.focusable().map(|hit| hit.action.clone());
        acts.collect::<Vec<_>>()
    };
    let [page, data_log, save] = &offered(&crew)[..] else {
        panic!("{:?}", offered(&crew));
    };
    assert_eq!(*page, Act::Open(PAGE));
    assert_eq!(
        *data_log,
        Act::Open(Popup::Tool(Tool::DataLogConfiguration))
    );
    assert!(matches!(save, Act::Open(Popup::Confirm { .. })));
    crew.tap(&Act::Open(PAGE));
    assert_eq!(
        offered(&crew),
        [NumberFor::EmptyArm, NumberFor::EmptyWeight].map(number),
        "the way back leads nowhere while nothing is changed"
    );
}

#[test]
fn an_empty_weight_is_typed_and_saved_and_the_pilot_finds_it() {
    let mut crew = at_the_page();
    for said in ["Empty Weight", "1697.4lbs", "Empty CG Arm", "40.26"] {
        assert_eq!(crew.lettered(said), 1, "{said}");
    }
    let papers = in_force(&crew);
    type_in(&mut crew, NumberFor::EmptyWeight, "1712.55");
    type_in(&mut crew, NumberFor::EmptyArm, "40.6");
    assert_eq!(crew.lettered("1712.5lbs") + crew.lettered("1712.6lbs"), 1);
    assert_eq!(crew.lettered("40.60"), 1);
    assert_eq!(in_force(&crew), papers, "it is not saved yet");
    crew.key(Key::Back);
    assert_eq!((crew.top(), is_in_the_mode(&crew)), (None, true));
    save(&mut crew);
    crew.pass(1.0);
    assert_eq!(crew.frame().brightness, 0.0, "it starts again");
    crew.pass(30.0);
    crew.tap(&Act::Continue);
    crew.pass(0.5);
    crew.key(Key::Menu);
    crew.key(Key::Menu);
    crew.tap(&Act::Instead(Popup::Tool(Tool::WeightBalance)));
    let other = Balance {
        weight_lb: 1_712.55,
        arm_in: 40.6,
    };
    assert_eq!(in_force(&crew), other);
    assert_eq!(crew.lettered("Arm 40.60"), 1);
}

/// The guide has no limits: these are Sim3X's. What is refused can be mended.
#[test]
fn what_no_aircraft_of_the_type_can_weigh_is_refused() {
    let mut crew = at_the_page();
    for (what, typed) in [
        (NumberFor::EmptyWeight, "169.7"),
        (NumberFor::EmptyWeight, "2550.5"),
        (NumberFor::EmptyArm, "4.03"),
        (NumberFor::EmptyArm, "402.6"),
    ] {
        type_in(&mut crew, what, typed);
        assert!(crew.unit.state.refused.is_some(), "{typed}");
        assert!(matches!(crew.top(), Some(Popup::Pad(_))));
        crew.key(Key::Back);
        assert_eq!(crew.top(), Some(&PAGE));
    }
    assert_eq!(crew.lettered("1697.4lbs"), 1);
    assert_eq!(crew.lettered("40.26"), 1);
}

/// Entering what stands in the keypad leaves the aircraft as it is, in either unit.
#[test]
fn a_value_that_is_only_looked_at_stays() {
    for kilograms in [false, true] {
        let mut flier = Flier::touring_in(n642sp());
        let mut units = flier.suite.settings.units;
        units.kilograms = kilograms;
        flier.send(Command::Set(Setting::Units(units)));
        let mut crew = in_the_mode(flier);
        let papers = in_force(&crew);
        crew.tap(&Act::Open(PAGE));
        let said = if kilograms { "769.9kg" } else { "1697.4lbs" };
        assert_eq!(crew.lettered(said), 1);
        for what in [NumberFor::EmptyWeight, NumberFor::EmptyArm] {
            type_in(&mut crew, what, "");
            assert_eq!(crew.top(), Some(&PAGE));
        }
        crew.key(Key::Back);
        save(&mut crew);
        crew.pass(30.0);
        assert_eq!(in_force(&crew), papers);
        assert_eq!(crew.flier.suite.load.empty, None);
    }
}

/// The guide has no way back to the papers: this one is Sim3X's.
#[test]
fn the_way_back_leads_to_the_papers() {
    let mut crew = at_the_page();
    let back = Act::Send(Command::Configure(ConfigurationCommand::RestoreEmpty));
    assert!(!crew.offers(|act| *act == back));
    type_in(&mut crew, NumberFor::EmptyWeight, "1712.5");
    crew.tap(&back);
    assert_eq!(crew.lettered("1697.4lbs"), 1);
    assert!(!crew.offers(|act| *act == back));
}

#[test]
fn data_logging_is_toggled_in_configuration_mode() {
    let mut crew = in_the_mode(Flier::touring());
    crew.tap(&Act::Open(Popup::Tool(Tool::DataLogConfiguration)));
    let disable = Act::Send(Command::Configure(ConfigurationCommand::DataLogging(false)));
    assert!(crew.offers(|act| *act == disable));
    crew.tap(&disable);
    crew.key(Key::Back);
    save(&mut crew);
    crew.pass(30.0);
    assert!(!crew.flier.suite.logs.data_logging);
}

/// Its cursor is always on something, and there is no flight for a knob to set.
#[test]
fn either_knob_moves_the_cursor_and_nothing_of_the_flight() {
    let mut crew = in_the_mode(Flier::touring());
    let before = crew.flier.suite.selections;
    assert_eq!(crew.lettered("Move Selector"), 2);
    let frame = |crew: &Crew| {
        let marks = crew.painted().into_iter();
        let framed = marks.filter(|mark| mark.colour == Theme::FOCUS);
        framed.count()
    };
    assert!(frame(&crew) > 0);
    for (knob, inner) in [(Knob::Left, true), (Knob::Right, false)] {
        crew.turn(knob, inner, 1);
        crew.press(knob);
        assert_eq!(crew.top(), Some(&Popup::Tool(Tool::DataLogConfiguration)));
        crew.key(Key::Back);
        crew.turn(knob, inner, 2);
        crew.press(knob);
        assert!(matches!(crew.top(), Some(Popup::Confirm { .. })));
        crew.key(Key::Back);
        crew.turn(knob, inner, 0);
        crew.press(knob);
        assert_eq!(crew.top(), Some(&PAGE));
        crew.key(Key::Back);
        assert_eq!(crew.top(), None);
    }
    assert_eq!(crew.flier.suite.selections, before);
    // No other key leads out of it.
    for key in [Key::Menu, Key::Nearest, Key::DirectTo, Key::Back] {
        crew.key(key);
        crew.hold(key);
        assert_eq!((crew.top(), is_in_the_mode(&crew)), (None, true), "{key:?}");
    }
}

/// What was changed and not saved is gone with the power, and with the three keys.
#[test]
fn what_is_not_saved_is_lost_with_the_power() {
    let mut crew = at_the_page();
    let papers = in_force(&crew);
    type_in(&mut crew, NumberFor::EmptyWeight, "1712.5");
    assert!(crew.flier.failures.switch("display-power", true));
    crew.pass(0.5);
    assert_eq!(crew.frame().brightness, 0.0);
    assert!(crew.flier.failures.switch("display-power", false));
    crew.pass(30.0);
    assert!(crew.offers(|act| *act == Act::Continue), "for the flight");
    assert_eq!((in_force(&crew), crew.top()), (papers, None));
    crew.hold(Key::Menu);
    crew.tap(&Act::Open(PAGE));
    assert_eq!(crew.lettered("1697.4lbs"), 1);
}
