//! The window that helps in an emergency, and the ways to it.

use sim_glass::Theme;

use sim3x_avionics::command::{Command, RadioCommand, Setting, TunerId};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::settings::{BAR_FIELDS, DataField, FlightField};

use super::checklists::{file, insert, ours};
use super::crew::Crew;
use super::painted::Shape;
use crate::unit::Key;
use crate::unit::act::{Act, FieldPlace, Page, Popup, Setup};

const COM: TunerId = TunerId::Com(0);

fn send(command: RadioCommand) -> Act {
    Act::Send(Command::Radio(command))
}

/// Within gliding reach of the first airport, with the window open.
pub(super) fn gliding() -> Crew {
    let mut crew = Crew::aboard();
    let field = crew.flier.world.airport("KTST").unwrap().point.at;
    crew.flier.at = field.moved(270.0, 2.0);
    crew.pass(6.0);
    crew.hold(Key::Nearest);
    assert_eq!(crew.top(), Some(&Popup::Emergency));
    crew
}

#[test]
fn it_opens_from_the_main_menu_by_the_held_key_and_from_the_bar() {
    let mut crew = Crew::aboard();
    crew.open(Popup::MainMenu);
    crew.tap(&Act::Instead(Popup::Emergency));
    assert_eq!(crew.top(), Some(&Popup::Emergency));
    crew.tap(&Act::Close);
    assert_eq!(crew.top(), None);

    // The key opens it over whatever else is open, and once however often it is held.
    crew.open(Popup::Timer);
    crew.hold(Key::Nearest);
    crew.hold(Key::Nearest);
    assert_eq!(crew.top(), Some(&Popup::Emergency));
    crew.key(Key::Back);
    assert_eq!(crew.top(), None);

    let shortcut = Act::Open(Popup::Emergency);
    assert!(!crew.offers(|act| *act == shortcut));
    crew.open(Popup::Setup(Setup::DataBar));
    let place = Act::Open(Popup::Field(FieldPlace::Bar(1)));
    crew.reach(|act| *act == place);
    crew.tap(&place);
    crew.reach(|act| *act == Act::Field(DataField::Emergency));
    crew.tap(&Act::Field(DataField::Emergency));
    crew.key(Key::Back);
    crew.tap(&shortcut);
    assert_eq!(crew.top(), Some(&Popup::Emergency));
}

/// However many fields the bar has, the button has its whole name, and they their values.
#[test]
fn the_button_on_the_bar_is_wide_enough_for_its_name() {
    let mut crew = Crew::aboard();
    let shortcut = Act::Open(Popup::Emergency);
    let field = |act: &Act| matches!(act, Act::Open(Popup::Field(FieldPlace::Bar(_))));
    for most in 1..=BAR_FIELDS {
        let mut bar = crew.flier.suite.settings.data_bar.clone();
        bar.most_fields = most;
        crew.flier.send(Command::Set(Setting::DataBar(bar.clone())));
        crew.look();
        let before = crew.unit.hits.iter().filter(|hit| field(&hit.action));
        let before = before.count();
        *bar.fields.first_mut().unwrap() = DataField::Emergency;
        crew.flier.send(Command::Set(Setting::DataBar(bar.clone())));
        crew.look();
        let after = crew.unit.hits.iter().filter(|hit| field(&hit.action));
        assert_eq!(after.count() + 1, before, "of {most}");
        assert_eq!(crew.words("Emergency").len(), 1, "with {most} fields");
        assert!(crew.offers(|act| *act == shortcut));
        *bar.fields.first_mut().unwrap() = DataField::Flight(FlightField::GroundSpeed);
        crew.flier.send(Command::Set(Setting::DataBar(bar)));
    }
}

#[test]
fn it_opens_too_with_the_instruments_on_the_whole_screen() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    assert!(!crew.unit.state.split);
    crew.hold(Key::Nearest);
    assert!(crew.offers(|act| *act == send(RadioCommand::Code(0o7700))));
    crew.key(Key::Back);
    assert!(crew.top().is_none() && !crew.unit.state.split);
}

#[test]
fn it_squawks_and_offers_the_emergency_frequency() {
    let mut crew = gliding();
    let active = crew.flier.suite.radios.com[0].active_khz;
    crew.tap(&send(RadioCommand::Code(0o7700)));
    assert_eq!(crew.flier.suite.radios.transponder.code, 0o7700);
    crew.tap(&send(RadioCommand::Standby(COM, 121_500)));
    let radio = &crew.flier.suite.radios.com[0];
    // Whom the pilot talks to now is not taken away.
    assert_eq!((radio.active_khz, radio.standby_khz), (active, 121_500));
    assert_eq!(crew.top(), Some(&Popup::Emergency));
}

#[test]
fn it_names_the_best_airport_with_its_runway_and_wind_and_tunes_its_frequency() {
    let mut crew = gliding();
    let best = crew.flier.suite.glide.best.clone().unwrap();
    assert_eq!(best.ident, "KTST");
    let runway = crew.flier.suite.glide.runway.clone().unwrap();
    let told = format!(
        "Runway {}   {:.0} x {:.0} ft   Hard Surface",
        runway.ident.unwrap(),
        runway.length_ft,
        runway.width_ft.unwrap()
    );
    for text in [
        "Best Glide Airport",
        &best.name,
        &told,
        "Wind 120° at 11 kt",
    ] {
        assert_eq!(crew.lettered(text), 1, "{text}");
    }
    let airport = crew.flier.world.airport("KTST").unwrap();
    let mut called = airport.frequencies.iter();
    let khz = called.find(|f| f.is_common()).unwrap().khz;
    crew.tap(&send(RadioCommand::Standby(COM, khz)));
    assert_eq!(crew.flier.suite.radios.com[0].standby_khz, khz);
    let green = crew.painted().into_iter();
    let mut green = green.filter(|mark| mark.shape == Shape::Filled && mark.colour == Theme::GREEN);
    let name = crew.words(&best.name)[0].middle();
    assert!(green.any(|mark| (mark.middle().y - name.y).abs() < 2.0));
}

#[test]
fn it_says_no_more_of_a_field_than_the_database_has() {
    let mut crew = gliding();
    let runway = crew.flier.suite.glide.runway.as_mut().unwrap();
    (runway.ident, runway.width_ft, runway.hard) = (None, None, None);
    runway.length_ft = 2_600.0;
    crew.look();
    assert_eq!(crew.lettered("Runway   2600 ft"), 1);
}

#[test]
fn it_says_when_nothing_is_within_reach() {
    let mut crew = Crew::aboard();
    crew.flier.suite.glide.best = None;
    crew.open(Popup::Emergency);
    assert_eq!(crew.lettered("None Within Glide Range"), 1);
}

#[test]
fn it_shows_the_checklists_for_emergencies_when_the_card_has_them() {
    let mut crew = gliding();
    let shows =
        |act: &Act| matches!(act, Act::All(acts) if acts.contains(&Act::Show(Page::Checklists)));
    assert!(!crew.offers(shows));
    crew.unit.state.popups.clear();
    insert(&mut crew, file(&ours()));
    crew.unit.state.show(Page::Map);
    crew.open(Popup::Emergency);
    crew.tap_on(shows);
    assert_eq!(crew.top(), None);
    assert_eq!(crew.unit.state.page, Page::Checklists);
    assert_eq!(crew.lettered("Fire During Start"), 1);
}
