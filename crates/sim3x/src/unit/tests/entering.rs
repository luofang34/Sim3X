//! Keypads.

use super::crew::Crew;
use super::setup;
use crate::unit::Key;
use crate::unit::act::{Act, Entry, KeyCap, NumberFor, Page, PointFor, Popup, Setup};
use sim3x_avionics::command::{Command, RadioCommand, Select, TunerId};
use sim3x_avionics::demo::Flier;

#[test]
fn a_frequency_is_typed_into_standby_and_swapped() {
    let mut crew = Crew::aboard();
    crew.tap(&Act::Enter(Entry::Frequency(TunerId::Com(0))));
    crew.enter("12345");
    let before = crew.flier.suite.radios.com[0].clone();
    assert_eq!(before.standby_khz, 123_450);
    crew.tap(&Act::Send(Command::Radio(RadioCommand::Swap(
        TunerId::Com(0),
    ))));
    let after = &crew.flier.suite.radios.com[0];
    assert_eq!(after.active_khz, 123_450);
    assert_eq!(after.standby_khz, before.active_khz, "they change places");
    assert_ne!(before.active_khz, before.standby_khz);
}

#[test]
fn what_no_radio_can_tune_is_refused_and_can_be_mended() {
    let mut crew = Crew::aboard();
    let before = crew.flier.suite.radios.com[0].standby_khz;
    crew.tap(&Act::Enter(Entry::Frequency(TunerId::Com(0))));
    crew.enter("99");
    assert!(crew.unit.state.refused.is_some());
    assert!(matches!(crew.top(), Some(Popup::Pad(_))));
    crew.tap(&Act::Key(KeyCap::Backspace));
    crew.tap(&Act::Close);
    assert_eq!(crew.flier.suite.radios.com[0].standby_khz, before);
}

#[test]
fn a_code_is_squawked() {
    let mut crew = Crew::aboard();
    crew.tap(&Act::Enter(Entry::Code));
    crew.enter("4271");
    assert_eq!(crew.flier.suite.radios.transponder.code, 0o4271);
    crew.tap(&Act::Send(Command::Radio(RadioCommand::Ident)));
    assert_eq!(crew.top(), None);
}

#[test]
fn the_boxes_round_the_instruments_are_typed_into() {
    let mut crew = Crew::aboard();
    crew.tap(&Act::Enter(Entry::Heading));
    crew.enter("125");
    crew.tap(&Act::Enter(Entry::Altitude));
    crew.enter("4500");
    crew.tap(&Act::Enter(Entry::Baro));
    crew.enter("3012");
    let selections = &crew.flier.suite.selections;
    assert!((selections.heading_deg - 125.0).abs() < 0.01);
    assert!((selections.altitude_ft.unwrap() - 4_500.0).abs() < 0.01);
    assert!((selections.baro_inhg - 30.12).abs() < 1e-6);
}

#[test]
fn a_waypoint_is_added_to_the_plan_by_its_identifier() {
    let mut crew = Crew::aboard();
    crew.on_own_plan();
    crew.unit.state.show(Page::Plan);
    crew.look();
    let end = crew.flier.suite.fms.plan.legs.len();
    crew.tap(&Act::Enter(Entry::Point(PointFor::Insert(end))));
    crew.enter("KIVY");
    let last = crew.flier.suite.fms.plan.legs.last().unwrap();
    assert_eq!(last.ident(), "KIVY");
}

#[test]
fn an_unknown_identifier_is_refused() {
    let mut crew = Crew::aboard();
    let end = crew.flier.suite.fms.plan.legs.len();
    crew.open(Popup::Pad(crate::unit::act::Pad::new(
        Entry::Point(PointFor::Insert(end)),
        &crew.flier.suite,
        crate::unit::planning::Worked::Active,
    )));
    crew.enter("QQQ");
    assert!(crew.unit.state.refused.is_some());
    assert_eq!(crew.flier.suite.fms.plan.legs.len(), end);
}

#[test]
fn a_descent_is_planned_with_numbers() {
    let mut crew = Crew::aboard();
    crew.on_own_plan();
    crew.open(Popup::Vnav);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::VnavAltitude)));
    crew.enter("1500");
    let profile = crew.flier.suite.vnav.profile.clone().unwrap();
    assert!((profile.altitude_ft - 1_500.0).abs() < 0.01);
    assert_eq!(crew.top(), Some(&Popup::Vnav));
}

/// The letters of the keyboard, line by line.
fn lines_of_letters(crew: &Crew) -> Vec<String> {
    let mut lines: Vec<(f32, String)> = Vec::new();
    for hit in &crew.unit.hits {
        let Act::Key(KeyCap::Type(letter)) = hit.action else {
            continue;
        };
        match lines.last_mut() {
            Some((y, line)) if (*y - hit.rect.y).abs() < 1.0 => line.push(letter),
            _ => lines.push((hit.rect.y, letter.to_string())),
        }
    }
    lines.into_iter().map(|(_, line)| line).collect()
}

#[test]
fn the_keyboard_has_its_letters_in_the_order_that_is_set_up() {
    let mut crew = Crew::aboard();
    for (format, letters) in [
        ("QWERTY", ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM "]),
        ("ABCDE", ["ABCDEFGHIJ", "KLMNOPQRS", "TUVWXYZ "]),
    ] {
        crew.open(Popup::Setup(Setup::Keyboard));
        setup::choose(&mut crew, "Keyboard Format", format);
        crew.key(Key::Back);
        crew.key(Key::DirectTo);
        crew.tap(&Act::Enter(Entry::Point(PointFor::Direct)));
        let lines = lines_of_letters(&crew);
        assert_eq!(lines, [&["1234567890"], letters.as_slice()].concat());
        crew.tap(&Act::Key(KeyCap::Type('K')));
        assert!(crew.lettered("K") > 0);
        crew.tap(&Act::Close);
        crew.key(Key::Back);
    }
}

/// Page 56: on the ground the altimeter is set so that it shows the height of the field, and
/// anywhere to the standard pressure.
#[test]
fn the_altimeter_is_set_for_the_field_on_the_ground_and_to_the_standard() {
    let mut crew = Crew::aboard();
    let called = |act: &Act, wanted: Select| *act == Act::SendClose(Command::Select(wanted));
    let field = |act: &Act| called(act, Select::BaroForField);
    let standard = |act: &Act| called(act, Select::Baro(29.92));
    let set = |crew: &Crew| crew.flier.suite.selections.baro_inhg;
    crew.flier = Flier::at(90.0, 0.2, 90.0);
    crew.flier.altitude_ft = 50.0;
    crew.flier.send(Command::Select(Select::Baro(30.42)));
    crew.pass(0.2);
    crew.tap(&Act::Enter(Entry::Baro));
    assert!(!crew.offers(field), "in the air");
    crew.tap_on(standard);
    assert!((set(&crew) - 29.92).abs() < 1e-6);
    assert_eq!(crew.top(), None);
    crew.flier.send(Command::Select(Select::Baro(30.42)));
    crew.flier.fault = |sensed| sensed.on_ground = true;
    crew.pass(0.2);
    let shown = |crew: &Crew| crew.flier.suite.flight.altitude_ft.unwrap();
    assert!(shown(&crew) > 450.0);
    crew.tap(&Act::Enter(Entry::Baro));
    assert!(crew.is_called(field, "Set For Field"));
    assert!(crew.is_called(standard, "Set To Standard"));
    crew.tap_on(field);
    crew.pass(0.2);
    // The field lies at 50 feet.
    assert!((shown(&crew) - 50.0).abs() < 10.0, "{}", shown(&crew));
}
