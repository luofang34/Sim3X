//! The emergency glide as the crew sees it and asks for it.

use std::time::Duration;

use sim_glass::{Rgba8, Theme, TouchPhase};

use sim3x_avionics::aircraft::GlideControl;
use sim3x_avionics::command::{Command, RadioCommand, Setting};
use sim3x_avionics::demo::FIELD;
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::emergency_glide::GlideCommand;
use sim3x_avionics::suite::settings::DataField;

use super::crew::Crew;
use super::painted::Shape;
use crate::unit::Key;
use crate::unit::act::{Act, MapAct, Page, PlanWindow, Popup};
use crate::unit::data_bar::{HEIGHT, STATUS_H};

const ACTIVE: &str = "Emergency Glide Active";

fn asks(command: GlideCommand) -> Act {
    Act::Send(Command::EmergencyGlide(command))
}

/// `nm` west of the first airport without an engine, in an aircraft whose navigator is asked
/// for the glide by `control`.
pub(super) fn silent(control: GlideControl, nm: f64) -> Crew {
    let mut crew = Crew::aboard();
    crew.flier.suite.aircraft.navigators.emergency_glide = control;
    crew.flier.at = FIELD.moved(270.0, nm);
    crew.flier.thrust = 0.0;
    crew.pass(6.0);
    crew
}

/// The same with the glide begun, and its window open.
pub(super) fn gliding(nm: f64) -> Crew {
    let mut crew = silent(GlideControl::Switch, nm);
    crew.hold(Key::Nearest);
    crew.tap(&asks(GlideCommand::Activate));
    assert!(is_active(&crew));
    crew
}

/// With no airport within reach.
pub(super) fn nowhere(crew: &mut Crew) {
    *crew = silent(GlideControl::Switch, 150.0);
    crew.hold(Key::Nearest);
}

fn is_active(crew: &Crew) -> bool {
    crew.flier.suite.emergency_glide.active.is_some()
}

fn destination(crew: &Crew) -> Option<&str> {
    let active = crew.flier.suite.emergency_glide.active.as_ref()?;
    Some(active.to.as_ref()?.airport.ident.as_str())
}

/// The colours `text` is lettered in.
fn colours(crew: &Crew, text: &str) -> Vec<Rgba8> {
    crew.words(text).iter().map(|word| word.colour).collect()
}

#[test]
fn an_aircraft_without_it_shows_nothing_of_it() {
    let mut crew = silent(GlideControl::None, 3.0);
    crew.hold(Key::Nearest);
    assert_eq!(crew.lettered("Emergency Mode"), 0);
    assert_eq!(crew.lettered("Best Glide Airport"), 1);
    crew.key(Key::Back);
    crew.hold(Key::DirectTo);
    assert_eq!(crew.top(), Some(&Popup::Direct));
    crew.flier
        .send(Command::EmergencyGlide(GlideCommand::Switch));
    crew.pass(1.0);
    assert!(!is_active(&crew));
}

#[test]
fn it_is_begun_and_ended_in_the_window_for_emergencies() {
    let mut crew = silent(GlideControl::Switch, 3.0);
    crew.hold(Key::Nearest);
    let begin = asks(GlideCommand::Activate);
    for text in ["Activate Emergency Mode", "No Emergency Mode Active"] {
        assert_eq!(crew.lettered(text), 1, "{text}");
    }
    // The button is grey while the aircraft has not been high enough.
    crew.flier.suite.emergency_glide.armed = false;
    crew.look();
    assert!(!crew.offers(|act| *act == begin));
    crew.flier.suite.emergency_glide.armed = true;
    crew.look();
    crew.tap(&begin);
    assert_eq!(destination(&crew), Some("KTST"));
    assert_eq!(colours(&crew, ACTIVE), [Theme::BLACK]);
    assert_eq!(crew.lettered("Activate Emergency Mode"), 0);
    let runway = crew.flier.suite.glide.runway.clone().unwrap();
    let told = format!(
        "Runway {}   {:.0} x {:.0} ft   Hard Surface",
        runway.ends.unwrap(),
        runway.length_ft,
        runway.width_ft.unwrap()
    );
    for text in ["Destination Info", &told, "Wind 120° at 11 kt"] {
        assert_eq!(crew.lettered(text), 1, "{text}");
    }
    assert!(colours(&crew, "KTST").contains(&Theme::MAGENTA));
    // The code of an aircraft in distress stays the pilot's to set.
    assert_ne!(crew.flier.suite.radios.transponder.code, 0o7700);
    crew.tap(&Act::Send(Command::Radio(RadioCommand::Code(0o7700))));
    assert_eq!(crew.flier.suite.radios.transponder.code, 0o7700);
    crew.tap(&asks(GlideCommand::Cancel));
    assert!(!is_active(&crew));
    assert_eq!((crew.lettered(ACTIVE), crew.lettered("GLD")), (0, 0));
}

#[test]
fn what_it_fails_by_stands_beside_its_state() {
    let mut crew = gliding(3.0);
    crew.flier.navigator = |sensed| sensed.navigator.fix = None;
    crew.pass(1.0);
    let error = "POSITION DATA ERROR";
    assert_eq!(colours(&crew, error), [Theme::WHITE]);
    assert_eq!(colours(&crew, ACTIVE), [Theme::BLACK]);
    assert!(crew.offers(|act| *act == asks(GlideCommand::Cancel)));
    crew.flier.navigator = |_| {};
    crew.pass(10.0);
    assert!(is_active(&crew));
    assert_eq!((crew.lettered(ACTIVE), crew.lettered(error)), (1, 0));
}

#[test]
fn it_shows_its_airport_on_the_map() {
    let mut crew = gliding(3.0);
    let there = Act::Map(MapAct::Go(FIELD));
    crew.tap_on(|act| matches!(act, Act::All(acts) if acts.contains(&there)));
    assert_eq!((crew.top(), crew.unit.state.page), (None, Page::Map));
    assert!(is_active(&crew));
}

#[test]
fn it_says_when_no_airport_is_within_reach() {
    let mut crew = Crew::aboard();
    nowhere(&mut crew);
    assert_eq!(crew.lettered("No Airports In Glide Range"), 1);
    crew.tap(&asks(GlideCommand::Activate));
    let find = "No Airport - Find Alternate Landing Area";
    assert_eq!(colours(&crew, find), [Theme::YELLOW]);
    assert_eq!(crew.lettered("Destination Info"), 0);
}

#[test]
fn the_box_the_alerts_and_the_ring_show_it() {
    let mut crew = silent(GlideControl::Switch, 3.0);
    let ring = |crew: &Crew, colour| {
        let painted = crew.painted().into_iter();
        let mut strokes = painted.filter(|mark| mark.shape == Shape::Stroke);
        strokes.any(|mark| mark.colour == colour && mark.at.len() > 30)
    };
    let mut map = crew.flier.suite.settings.map;
    map.glide_ring = true;
    crew.flier.send(Command::Set(Setting::Map(map)));
    crew.look();
    assert!(ring(&crew, Theme::CYAN) && !ring(&crew, Theme::YELLOW));
    crew.hold(Key::DirectTo);
    assert!(is_active(&crew));
    crew.pass(6.0);
    assert!(ring(&crew, Theme::YELLOW) && !ring(&crew, Theme::CYAN));
    assert_eq!(crew.lettered("GLD"), 1);
    let told = &crew.flier.suite.alerts.crew;
    let alert = told.iter().find(|alert| alert.text == "GLIDE").unwrap();
    assert_eq!(alert.level, AlertLevel::Caution);
}

/// A glide with every message read, and no window open.
fn settled() -> Crew {
    let mut crew = gliding(3.0);
    crew.flier.suite.alerts.see_messages();
    crew.key(Key::Back);
    crew
}

/// Puts the button for emergencies among the fields of the bar above.
pub(super) fn with_its_field(crew: &mut Crew) {
    let mut bar = crew.flier.suite.settings.data_bar.clone();
    *bar.fields.first_mut().unwrap() = DataField::Emergency;
    crew.flier.send(Command::Set(Setting::DataBar(bar)));
    crew.look();
}

const SHORTCUT: Act = Act::Open(Popup::Emergency);

#[test]
fn a_flat_field_stands_in_the_place_of_the_messages() {
    let mut crew = settled();
    assert_eq!(colours(&crew, "Glide"), [Theme::BLACK]);
    assert!(crew.words("Messages").is_empty());
    // It has square corners, and fills its field between the lines round it.
    let word = crew.words("Glide")[0].middle();
    let mut surfaces = crew.painted();
    surfaces.retain(|mark| mark.shape == Shape::Filled && mark.colour == Theme::YELLOW);
    let field = surfaces.iter().find(|mark| mark.covers(word)).unwrap();
    assert_eq!(field.at.len(), 4);
    let height = 2.0 * (field.middle().y - field.at[0].y).abs();
    assert!((height - (STATUS_H - 3.0)).abs() < 0.1, "{height}");
    crew.tap(&SHORTCUT);
    assert_eq!(crew.top(), Some(&Popup::Emergency));
}

#[test]
fn a_message_to_be_read_has_its_place_back() {
    let mut crew = settled();
    crew.flier.suite.alerts.tell("Something", 0.0);
    crew.look();
    assert!(crew.words("Glide").is_empty());
    crew.tap(&Act::Open(Popup::Messages));
    crew.key(Key::Back);
    assert_eq!(crew.words("Glide").len(), 1);
}

#[test]
fn the_button_for_emergencies_of_the_bar_above_is_the_one_that_changes() {
    let mut crew = settled();
    with_its_field(&mut crew);
    // One of the two, and never both.
    assert_eq!(colours(&crew, "Glide"), [Theme::BLACK]);
    assert!(crew.words("Glide")[0].middle().y < HEIGHT);
    assert_eq!(crew.words("Messages").len(), 1);
    assert_eq!(crew.lettered("Emergency"), 0);
    crew.flier.suite.alerts.tell("Something", 0.0);
    crew.look();
    assert_eq!(crew.words("Glide").len(), 1);
    crew.tap(&SHORTCUT);
    assert_eq!(crew.top(), Some(&Popup::Emergency));
    crew.tap(&asks(GlideCommand::Cancel));
    crew.key(Key::Back);
    assert!(crew.words("Glide").is_empty());
    assert_eq!(crew.lettered("Emergency"), 1);
}

/// Rests a finger on the Direct-To key of the external navigator for `seconds`.
fn rest(crew: &mut Crew, seconds: f64) {
    crew.at_navigator();
    let key = Act::Open(Popup::Direct);
    let at = crew.place(|act| *act == key).unwrap();
    crew.touch(0, TouchPhase::Down, at);
    crew.now += Duration::from_secs_f64(seconds);
    if let Some(command) = crew.unit.held(crew.now) {
        crew.flier.send(command);
    }
    assert_eq!(crew.unit.held(crew.now), None);
    crew.touch(0, TouchPhase::Up, at);
    crew.pass(0.1);
}

#[test]
fn the_held_key_of_the_navigator_begins_it_unless_there_is_a_switch() {
    let mut crew = silent(GlideControl::Keys, 3.0);
    rest(&mut crew, 1.5);
    assert_eq!(crew.top(), Some(&Popup::Direct));
    assert!(!is_active(&crew));
    rest(&mut crew, 2.0);
    assert!(is_active(&crew));
    let navigator = Popup::Plan(PlanWindow::Navigator);
    assert_eq!(crew.top(), Some(&navigator), "the key does nothing more");
    for control in [GlideControl::Switch, GlideControl::None] {
        let mut crew = silent(control, 3.0);
        rest(&mut crew, 2.5);
        assert!(!is_active(&crew), "{control:?}");
        assert_eq!(crew.top(), Some(&Popup::Direct));
    }
}

#[test]
fn an_airport_that_comes_within_reach_is_taken_at_the_navigator() {
    let mut crew = silent(GlideControl::Switch, 150.0);
    crew.hold(Key::DirectTo);
    crew.at_navigator();
    let take = asks(GlideCommand::FlyOffered);
    assert!(is_active(&crew) && !crew.offers(|act| *act == take));
    crew.flier.at = FIELD.moved(270.0, 4.0);
    crew.pass(6.0);
    assert_eq!(destination(&crew), None);
    assert_eq!(crew.lettered("Glide To KTST"), 1);
    crew.tap(&take);
    assert_eq!(destination(&crew), Some("KTST"));
    assert!(!crew.offers(|act| *act == take));
}
