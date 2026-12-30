//! What the compass says of the navigator that steers.

use sim_glass::{Rect, Rgba8, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::{NavCommand, RadioCommand, TunerId};
use sim3x_avionics::demo::{LOCALIZER_KHZ, VOR_KHZ};
use sim3x_avionics::sensed::{GpsFix, NavigatorLink, Sensed};
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral};
use sim3x_avionics::suite::fms::{NavigatorCommand, PlanCommand, PlanSource};
use sim3x_avionics::suite::nav::{BearingSource, NavSource};

use super::super::album::instruments::approaching;
use super::super::ink::Ink;
use super::{Crew, card, follow_localizer, full, layout};
use crate::unit::act::{Act, Entry, Popup};
use crate::unit::planning::Worked;

/// A word on the compass, left or right of its middle, with its colour.
type Word = (&'static str, Rgba8);

/// Which of `words` stands on the compass on the side where the course lies `right` or left
/// of its middle.
fn on_card(crew: &Crew, words: &[&'static str], right: bool) -> Option<Word> {
    words.iter().find_map(|word| {
        let marks = crew.words(word);
        let mut marks = marks.iter().filter(|mark| card().contains(mark.at[0]));
        let mark = marks.find(|mark| (mark.at[0].x > layout().compass.x) == right)?;
        Some((*word, mark.colour))
    })
}

/// The word that tells of the navigator, on the lower left, and the one for flight by
/// sight, on the lower right.
fn told(crew: &Crew) -> (Option<Word>, Option<Word>) {
    let left = on_card(crew, &["LOI", "REV", "INT", "MSG"], false);
    (left, on_card(crew, &["VFR"], true))
}

fn choose(crew: &mut Crew, source: PlanSource) {
    crew.flier.send(Command::Plan(PlanCommand::Source(source)));
    crew.pass(0.2);
}

fn doubt(fix: &mut Option<GpsFix>) {
    if let Some(fix) = fix {
        fix.integrity_lost = true;
    }
}

#[test]
fn a_failed_navigator_is_told_in_yellow_and_a_chosen_change_is_not() {
    let mut crew = full();
    assert_eq!(told(&crew), (None, None));
    choose(&mut crew, PlanSource::Internal);
    let by_choice = (Some(("INT", Theme::CYAN)), Some(("VFR", Theme::MAGENTA)));
    assert_eq!(told(&crew), by_choice);
    choose(&mut crew, PlanSource::Navigator);
    assert_eq!(told(&crew), (None, None));

    let failures: [fn(&mut Sensed); 3] = [
        |sensed| sensed.navigator.link = NavigatorLink::Silent,
        |sensed| sensed.navigator.link = NavigatorLink::PlanLost,
        |sensed| sensed.navigator.fix = None,
    ];
    let reverted = (Some(("REV", Theme::YELLOW)), Some(("VFR", Theme::YELLOW)));
    for failure in failures {
        crew.flier.navigator = failure;
        crew.pass(0.2);
        assert_eq!(told(&crew), reverted);
        // The needle and the plan stay: the display's own receiver flies on along them.
        assert!(crew.flier.suite.nav.cdi.right.is_some());
        crew.flier.navigator = |_| {};
        crew.pass(8.0);
        assert_eq!(told(&crew), (None, None));
    }
}

#[test]
fn a_message_of_the_navigator_is_told_until_it_is_read() {
    let mut crew = full();
    let msg = Some(("MSG", Theme::YELLOW));
    let plan = crew.flier.suite.fms.plan.clone();
    let receive = PlanCommand::Receive(Box::new(plan));
    crew.flier.send(Command::Plan(receive));
    crew.pass(0.2);
    assert_eq!(told(&crew), (msg, None));
    let read = Command::Navigator(NavigatorCommand::ReadMessages);
    crew.flier.send(read);
    crew.pass(0.2);
    assert_eq!(told(&crew), (None, None));
    crew.flier.navigator = |sensed| sensed.navigator.message = true;
    crew.pass(0.2);
    assert_eq!(told(&crew), (msg, None));
    // While a radio is followed the compass is that of the radio.
    follow_localizer(&mut crew);
    assert_eq!(told(&crew), (None, None));
}

#[test]
fn a_position_nobody_vouches_for_is_told_of_the_receiver_that_steers() {
    let mut crew = full();
    let loi = Some(("LOI", Theme::YELLOW));
    crew.flier.navigator = |sensed| doubt(&mut sensed.navigator.fix);
    crew.pass(0.2);
    assert_eq!(told(&crew), (loi, None));
    choose(&mut crew, PlanSource::Internal);
    let own = (Some(("INT", Theme::CYAN)), Some(("VFR", Theme::MAGENTA)));
    assert_eq!(told(&crew), own);
    crew.flier.navigator = |sensed| doubt(&mut sensed.gps);
    crew.pass(0.2);
    assert_eq!(told(&crew).0, loi);
    crew.flier.navigator = |_| {};
    crew.flier.gps = false;
    crew.pass(0.2);
    assert_eq!(told(&crew).0, loi);
}

#[test]
fn a_glidepath_nobody_vouches_for_is_gone_past_the_final_fix() {
    let mut crew = approaching("R09", 4.0, 0.0, 1_400.0);
    assert!(!crew.reads("GP", Theme::YELLOW) && crew.flier.suite.fms.glidepath.is_some());
    crew.flier.fault = |sensed| doubt(&mut sensed.gps);
    crew.pass(0.2);
    // Lettered in two lines.
    assert!(crew.reads("NO", Theme::YELLOW) && crew.reads("GP", Theme::YELLOW));
    assert_eq!(told(&crew).0, Some(("LOI", Theme::YELLOW)));
}

/// The word on the button within the frame `name` of the options, and its colour.
fn source(crew: &Crew, name: &str) -> (String, Rgba8) {
    let ink = Ink::of(crew.frame());
    let frame = ink.words.iter().find(|word| word.text == name).unwrap().at;
    let button = Rect::centred(pt(frame.x, frame.y + 52.0), 130.0, 60.0);
    // The window lies over the instruments: its word is the uppermost.
    let word = ink.words_in(button).last().unwrap();
    (word.text.clone(), word.colour)
}

/// Page 13: the button turns from one source to the next, and that of the plan beside it is
/// the one of the page of the plan.
#[test]
fn the_sources_of_the_needle_and_of_the_plan_are_chosen_in_the_options() {
    let mut crew = full();
    let gps = NavSource::Gps;
    let table = [
        ("VOR2", NavSource::Vloc(1), PlanSource::Navigator),
        ("Internal GPS", gps, PlanSource::Internal),
        ("LOC1", NavSource::Vloc(0), PlanSource::Internal),
        ("GPS", gps, PlanSource::Navigator),
    ];
    for (name, source, plan) in table {
        crew.open(Popup::PfdOptions);
        crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(c)) if c.title == "CDI Source"));
        crew.choose(name);
        let suite = &crew.flier.suite;
        assert_eq!(
            (suite.nav.source, suite.fms.source),
            (source, plan),
            "{name}"
        );
        crew.unit.state.popups.clear();
    }
    crew.open(Popup::PfdOptions);
    let external = ("External".to_owned(), Theme::WHITE);
    assert_eq!(source(&crew, "FPL Source"), external);
    let internal = PlanCommand::Source(PlanSource::Internal);
    crew.tap(&Act::Send(Command::Plan(internal)));
    assert_eq!(crew.flier.suite.fms.source, PlanSource::Internal);
    assert_eq!(source(&crew, "FPL Source").0, "Internal");
}

#[test]
fn a_course_held_at_the_navigator_is_changed_and_let_go_on_the_display() {
    let mut crew = full();
    // First it is held there: the display's own button does nothing.
    let mine = Act::Enter(Entry::Obs(Worked::Active));
    let asks = |act: &Act| matches!(act, Act::Open(Popup::Confirm { .. }));
    assert!(!crew.offers(|act| *act == mine) && !crew.offers(asks));
    let hold = Worked::Navigator.command(PlanCommand::Obs(Some(95.0)));
    crew.flier.send(hold);
    crew.pass(0.2);
    crew.tap(&mine);
    crew.enter("110");
    let held = |crew: &Crew| crew.flier.suite.fms.navigator.flown.obs_deg();
    assert_eq!(held(&crew), Some(110.0));
    crew.tap(&mine);
    crew.tap(&Act::SendClose(Command::Plan(PlanCommand::Obs(None))));
    assert_eq!((held(&crew), crew.top()), (None, None));
}

#[test]
fn the_course_of_a_range_is_synchronised_from_its_keypad() {
    let mut crew = full();
    let radio = RadioCommand::Active(TunerId::Nav(0), VOR_KHZ);
    crew.flier.send(Command::Radio(radio));
    crew.flier
        .send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    let bearing = NavCommand::Bearing(0, BearingSource::Vloc(0));
    crew.flier.send(Command::Nav(bearing));
    crew.pass(0.5);
    crew.tap(&Act::Enter(Entry::Course));
    assert_eq!(crew.lettered("Sync"), 1);
    crew.tap_on(|act| format!("{act:?}").contains("CentreCourse"));
    let nav = &crew.flier.suite.nav;
    let to = nav.bearings[0].bearing_deg.unwrap();
    assert!(
        (nav.cdi.course_deg - to).abs() < 1.0,
        "{} {to}",
        nav.cdi.course_deg
    );
    assert!(nav.cdi.right.unwrap().abs() < 0.15);
}

#[test]
fn a_pointer_to_the_best_airport_is_chosen_in_the_options() {
    let mut crew = full();
    crew.open(Popup::PfdOptions);
    crew.tap_on(
        |act| matches!(act, Act::Open(Popup::Choices(c)) if c.title == "Bearing Pointer 1"),
    );
    crew.choose("Best Airport");
    crew.unit.state.popups.clear();
    // The glide is worked out every few seconds only.
    crew.pass(12.0);
    let nav = &crew.flier.suite.nav;
    assert_eq!(nav.bearing_sources[0], BearingSource::BestAirport);
    let best = crew.flier.suite.glide.pointed.as_ref().unwrap();
    assert_eq!(nav.bearings[0].ident, *best.ident);
    assert_eq!(crew.words(&best.ident.clone()).len(), 1, "its window");
}

#[test]
fn a_localizer_met_from_behind_is_still_called_a_localizer() {
    let mut crew = full();
    // East of the field, flying west along the course for a landing to the east.
    crew.flier.at = sim3x_avionics::demo::FIELD.moved(90.0, 6.0);
    crew.flier.heading_true = 270.0;
    follow_localizer(&mut crew);
    let press = |key| Command::Afcs(key);
    crew.flier.send(press(AfcsKey::Autopilot));
    crew.flier.send(press(AfcsKey::Navigation));
    crew.pass(1.0);
    assert_eq!(crew.flier.suite.afcs.lateral(), Some(Lateral::BackCourse));
    assert!(on_card(&crew, &["LOC1"], false).is_some());
    assert_eq!(on_card(&crew, &["BC"], false), None);
    assert_eq!(on_card(&crew, &["BC"], true), None);
}

/// The compass and the options have one name for a receiver, that of its frequency.
#[test]
fn a_receiver_that_hears_nothing_keeps_the_name_of_its_frequency() {
    let mut crew = full();
    let names = ["LOC1", "LOC2", "VOR1", "VOR2", "VLOC1", "VLOC2"];
    let offered = |crew: &mut Crew, source: &Command| {
        crew.open(Popup::PfdOptions);
        crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(c)) if c.title == "CDI Source"));
        let Some(Popup::Choices(choices)) = crew.unit.state.popups.pop() else {
            panic!("no sources are offered");
        };
        crew.unit.state.popups.clear();
        let mut options = choices.options.into_iter();
        let found = options.find(|(_, act)| *act == Act::SendClose(source.clone()));
        found.map(|(name, _)| name)
    };
    for (receiver, khz, name) in [
        (0, LOCALIZER_KHZ, "LOC1"),
        (1, LOCALIZER_KHZ, "LOC2"),
        (0, VOR_KHZ, "VOR1"),
        (1, VOR_KHZ, "VOR2"),
    ] {
        let tune = RadioCommand::Active(TunerId::Nav(receiver), khz);
        crew.flier.send(Command::Radio(tune));
        let source = Command::Nav(NavCommand::Source(NavSource::Vloc(receiver)));
        crew.flier.send(source.clone());
        for hears in [true, false, true] {
            crew.flier.fault = if hears {
                |_| {}
            } else {
                |sensed| sensed.nav = [None, None]
            };
            crew.pass(0.5);
            let needle = crew.flier.suite.nav.cdi.right;
            assert_eq!(needle.is_some(), hears, "{khz}");
            let told = on_card(&crew, &names, false);
            assert_eq!(told, Some((name, Theme::GREEN)), "{khz} {hears}");
            assert_eq!(offered(&mut crew, &source).as_deref(), Some(name));
        }
    }
}
