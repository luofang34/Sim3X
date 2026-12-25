//! The messages of the system.

use std::time::Duration;

use sim_glass::{Rect, Rgba8, Theme, pt};

use super::crew::Crew;
use super::painted::{Mark, Shape};
use crate::unit::Key;
use crate::unit::act::{Act, Popup, Tool};
use sim3x_avionics::Suite;
use sim3x_avionics::command::{AlertCommand, Command};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::memory::Memory;
use sim3x_avionics::suite::proximity::ProximityCommand;

const LOST: &str = "Lost Satellite Reception";

fn unread(crew: &Crew) -> Vec<&str> {
    let messages = crew.flier.suite.alerts.messages.iter();
    let new = messages.filter(|message| !message.seen);
    new.map(|message| message.text.as_str()).collect()
}

#[test]
fn a_message_calls_the_crew_until_it_is_read_and_goes_with_its_cause() {
    let mut crew = Crew::aboard();
    let open = Act::Open(Popup::Messages);
    assert!(!unread(&crew).contains(&LOST));
    crew.flier.gps = false;
    crew.pass(2.0);
    assert!(unread(&crew).contains(&LOST));
    crew.tap(&open);
    assert_eq!(crew.lettered(LOST), 1);
    crew.key(Key::Back);
    assert_eq!((crew.top(), unread(&crew)), (None, Vec::new()));
    // It has been read, but the signal is still lost.
    crew.tap(&open);
    assert_eq!(crew.lettered(LOST), 1);
    crew.flier.gps = true;
    crew.pass(2.0);
    assert_eq!(crew.lettered(LOST), 0);
}

/// The letters of the word at the foot of the display, and whether they stand on a yellow
/// plate, each time they look another way within two seconds.
fn calls(crew: &mut Crew) -> Vec<(Rgba8, bool)> {
    let mut seen = Vec::new();
    for _ in 0..16 {
        crew.now += Duration::from_millis(125);
        crew.look();
        let word = crew.words("Messages").remove(0);
        let plates = crew.painted_in(Rect::centred(word.middle(), 90.0, 24.0), Theme::YELLOW);
        let plate = plates.iter().any(|mark| {
            mark.shape == Shape::Filled && mark.at.len() == 4 && mark.covers(word.middle())
        });
        if !seen.contains(&(word.colour, plate)) {
            seen.push((word.colour, plate));
        }
    }
    seen
}

#[test]
fn the_word_at_the_foot_flashes_in_yellow_until_the_messages_were_seen() {
    let mut crew = Crew::aboard();
    let calm = calls(&mut crew);
    assert!(calm.len() == 1 && calm[0].0 != Theme::YELLOW && !calm[0].1);
    crew.flier.gps = false;
    crew.pass(2.0);
    let flashing = calls(&mut crew);
    assert_eq!(flashing.len(), 2, "{flashing:?}");
    assert!(flashing.contains(&(Theme::BLACK, true)) && flashing.contains(&(Theme::YELLOW, false)));
    crew.tap(&Act::Open(Popup::Messages));
    crew.key(Key::Back);
    assert_eq!(calls(&mut crew), [(Theme::YELLOW, false)], "it was seen");
}

#[test]
fn the_messages_are_among_the_tools() {
    let mut crew = Crew::aboard();
    crew.flier.fault = |sensed| sensed.demonstration = true;
    crew.pass(1.0);
    crew.key(Key::Menu);
    crew.key(Key::Menu);
    crew.tap(&Act::Open(Popup::Tool(Tool::More)));
    crew.tap(&Act::Open(Popup::Messages));
    assert_eq!(crew.top(), Some(&Popup::Messages));
    assert_eq!(crew.lettered("Demo Mode - Do not use for navigation"), 1);
}

/// In the circle around the airport it stands at the edge of.
pub(super) fn alarmed() -> Crew {
    let mut crew = Crew::aboard();
    let point = crew.flier.world.airport("KTST").unwrap().point;
    crew.flier.at = point.at.moved(270.0, 0.8);
    crew.pass(1.0);
    crew.flier.send(Command::Alert(AlertCommand::SeeMessages));
    let circle = ProximityCommand::Add(Box::new(point));
    crew.flier.send(Command::Proximity(circle));
    crew.pass(1.0);
    crew
}

const ALARM: &str = "Proximity Alarm KTST";

fn plate(crew: &Crew) -> Option<Mark> {
    crew.words(ALARM).into_iter().next()
}

#[test]
fn a_new_message_about_the_flight_stands_over_the_foot_of_the_page() {
    let mut crew = alarmed();
    let told = plate(&crew).unwrap();
    assert_eq!(told.colour, Theme::BLACK);
    assert!(told.middle().x > 720.0 && told.middle().y > 650.0);
    // It goes by itself, and is still unread.
    crew.pass(10.0);
    assert!(plate(&crew).is_none());
    assert!(unread(&crew).contains(&ALARM));
}

#[test]
fn the_bar_under_it_can_still_be_touched() {
    let mut crew = alarmed();
    let plate = plate(&crew).unwrap().middle();
    let bar = |act: &Act| *act == Act::Open(Popup::SelectPage);
    let bar = crew.unit.hits.iter().find(|hit| bar(&hit.action)).unwrap();
    let edge = pt(plate.x, bar.rect.y + 1.0);
    crew.finger(&[edge]);
    assert_eq!(crew.top(), Some(&Popup::SelectPage));
}

#[test]
fn a_touch_on_it_opens_the_messages_and_a_read_one_does_not_come_back() {
    let mut crew = alarmed();
    let at = plate(&crew).unwrap().middle();
    crew.finger(&[at]);
    assert_eq!(crew.top(), Some(&Popup::Messages));
    assert!(plate(&crew).is_some_and(|word| word.colour != Theme::BLACK));
    crew.key(Key::Back);
    assert_eq!((crew.top(), plate(&crew)), (None, None));
}

#[test]
fn it_waits_for_a_window_to_be_closed_and_stands_on_the_whole_screen_too() {
    let mut crew = alarmed();
    crew.pass(11.0);
    let circle = ProximityCommand::Remove(0);
    crew.flier.send(Command::Proximity(circle));
    crew.pass(1.0);
    crew.open(Popup::MainMenu);
    let point = crew.flier.world.airport("KTST").unwrap().point;
    let circle = ProximityCommand::Add(Box::new(point));
    crew.flier.send(Command::Proximity(circle));
    crew.pass(30.0);
    assert!(unread(&crew).contains(&ALARM) && plate(&crew).is_none());
    crew.key(Key::Back);
    crew.pass(9.0);
    assert!(plate(&crew).is_some());
    crew.pass(2.0);
    assert!(plate(&crew).is_none());

    let mut crew = alarmed();
    crew.hold(Key::Back);
    assert!(!crew.unit.state.split);
    // It leaves the compass and the bar beneath it free.
    let at = plate(&crew).unwrap().middle();
    assert!(at.x > 1_000.0 && at.y < 725.0, "{at:?}");
}

#[test]
fn a_message_about_what_is_installed_waits_in_the_list() {
    let mut crew = Crew::aboard();
    crew.flier.fault = |sensed| sensed.demonstration = true;
    crew.pass(1.0);
    let told = "Demo Mode - Do not use for navigation";
    assert!(unread(&crew).contains(&told));
    assert_eq!(crew.lettered(told), 0);
}

/// Three lines of it: as much as a crew that has lost all its data has to read.
#[test]
fn a_long_message_can_be_read_to_its_end() {
    let mut crew = Crew::aboard();
    let aircraft = crew.flier.suite.aircraft.clone();
    crew.flier.suite.alerts = Suite::remembering(aircraft, Memory::default()).alerts;
    let told = crew.flier.suite.alerts.messages[0].text.clone();
    crew.open(Popup::Messages);
    let words = crew
        .painted()
        .into_iter()
        .filter_map(|mark| match mark.shape {
            // Neither a blank nor a short number elsewhere is a part of it.
            Shape::Word(word) if word.trim().len() > 3 && told.contains(&word) => Some(word),
            _ => None,
        });
    let lines: Vec<String> = words.collect();
    assert_eq!(lines.join(" "), told);
}

#[test]
fn the_latest_message_is_the_first_of_the_list() {
    let mut crew = alarmed();
    crew.flier.gps = false;
    crew.pass(2.0);
    crew.open(Popup::Messages);
    let texts: Vec<String> = crew
        .flier
        .suite
        .alerts
        .messages
        .iter()
        .map(|m| m.text.clone())
        .collect();
    assert!(texts.len() > 1);
    let down: Vec<f32> = texts
        .iter()
        .map(|text| crew.words(text)[0].middle().y)
        .collect();
    assert!(down.is_sorted(), "{texts:?} {down:?}");
}
