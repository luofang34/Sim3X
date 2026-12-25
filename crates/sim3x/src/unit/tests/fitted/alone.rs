//! A display without an external navigator, which flies the final course of an approach
//! itself.

use sim3x_avionics::Command;
use sim3x_avionics::aircraft::{GlideControl, Navigators, OwnProcedures};
use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::navdata::ProcedureKind;
use sim3x_avionics::suite::fms::{PlanCommand, PlanLeg};

use super::super::crew::Crew;
use super::aboard;
use crate::unit::Key;
use crate::unit::act::{Act, Choices, HazardWindow, Page, PlanWindow, Popup, Setup};
use crate::unit::popup::choose_radio;

const LOCALIZER_KHZ: u32 = 110_300;

/// Under way with nothing but the display to navigate by.
pub(in crate::unit::tests) fn alone() -> Crew {
    aboard(|aircraft| {
        aircraft.navigators = Navigators {
            external: false,
            own_procedures: OwnProcedures::FinalCourse,
            emergency_glide: GlideControl::None,
        };
    })
}

/// The approaches of the field.
pub(in crate::unit::tests) fn approaches() -> Popup {
    Popup::Procedures {
        airport: "KTST".to_owned(),
        kind: ProcedureKind::Approach,
    }
}

/// One of them.
pub(in crate::unit::tests) fn approach(key: &str) -> Popup {
    Popup::Procedure {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
    }
}

/// Loads the ILS approach, and flies to it if told to.
pub(in crate::unit::tests) fn load(crew: &mut Crew, activate: bool) {
    crew.open(approach("I09"));
    crew.tap_on(|act| match act {
        Act::All(acts) => acts.iter().any(|act| {
            matches!(act, Act::Send(Command::Plan(PlanCommand::Load { activate: now, .. }))
                if *now == activate)
        }),
        _ => false,
    });
}

fn idents(crew: &Crew) -> Vec<&str> {
    let legs = &crew.flier.suite.fms.plan.legs;
    legs.iter().map(PlanLeg::ident).collect()
}

/// Every place that names the external navigator, and how many of the names it has.
fn named(crew: &mut Crew) -> Vec<usize> {
    let mut found = Vec::new();
    let mut look = |crew: &mut Crew, popup, names: &[&str]| {
        crew.open(popup);
        found.extend(names.iter().map(|name| crew.lettered(name)));
        crew.unit.state.popups.clear();
        crew.look();
    };
    look(crew, Popup::MainMenu, &["Navigator"]);
    look(crew, Popup::Direct, &["FPL Source"]);
    look(crew, Popup::Setup(Setup::Navigation), &["External"]);
    crew.unit.state.page = Page::Plan;
    crew.key(Key::Menu);
    found.extend(["FPL Source", "Send to Navigator"].map(|name| crew.lettered(name)));
    crew.unit.state.popups.clear();
    crew.look();
    found.extend(["INT", "VFR"].map(|name| crew.words(name).len()));
    found
}

#[test]
fn a_display_that_stands_alone_names_no_navigator() {
    let mut crew = alone();
    assert_eq!(named(&mut crew), [0; 7]);
    assert!(crew.flier.suite.fms.guidance.is_some(), "it navigates");
    assert_eq!(crew.words("1.25").len() + crew.words("1.25NM").len(), 1);
    let messages = &crew.flier.suite.alerts.messages;
    assert!(messages.iter().all(|message| !message.text.contains("GPS")));
    assert_eq!(
        crew.marked("NO ADSB"),
        0,
        "the transponder knows where it is"
    );
    crew.open(Popup::Hazard(HazardWindow::DataLink));
    assert_eq!(crew.lettered("Valid (Internal)"), 1);
    let mut crew = Crew::aboard();
    crew.on_own_plan();
    assert!(named(&mut crew).iter().all(|times| *times > 0));
}

#[test]
fn it_loads_the_final_course_of_an_approach() {
    let mut crew = alone();
    crew.open(approaches());
    assert_eq!(crew.lettered("Select Approach"), 1);
    assert_eq!(crew.lettered("Departure"), 0);
    assert_eq!(crew.lettered("LPV"), 0, "it gives no glidepath");
    crew.open(approach("I09"));
    let shown = ["Transition", "INTER", "FINAL", "RW09", "MISSD"].map(|text| crew.lettered(text));
    assert_eq!(shown, [0, 0, 1, 1, 0]);
    crew.unit.state.popups.clear();
    load(&mut crew, false);
    assert_eq!(idents(&crew), ["VPBRG", "FINAL", "RW09"]);
    assert_eq!(crew.flier.suite.fms.active_index(), Some(0));
    load(&mut crew, true);
    assert_eq!(crew.flier.suite.fms.active_index(), Some(1));
    // It is flown straight to the first fix, and from vectors when the pilot says so.
    assert!(!crew.flier.suite.fms.on_vectors());
    crew.unit.state.page = Page::Plan;
    crew.key(Key::Menu);
    assert_eq!(crew.lettered("Missed Approach"), 0);
    crew.tap(&Act::Send(Command::Plan(PlanCommand::VectorsToFinal)));
    assert!(crew.flier.suite.fms.on_vectors());
}

/// The window of a leg has the button for it, as the menu of the page has.
#[test]
fn a_leg_of_the_approach_offers_to_activate_it() {
    let mut crew = alone();
    load(&mut crew, false);
    assert!(!crew.flier.suite.fms.approach_active());
    crew.unit.state.popups.clear();
    crew.unit.state.show(Page::Plan);
    crew.look();
    crew.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    let activate = Act::Send(Command::Plan(PlanCommand::ActivateApproach));
    crew.tap_on(|act| matches!(act, Act::All(acts) if acts[0] == activate));
    assert!(crew.flier.suite.fms.approach_active());
}

#[test]
fn the_frequency_of_an_approach_is_tuned_from_its_window() {
    let mut crew = alone();
    let first = TunerId::Nav(0);
    let tune = |id| Command::Radio(RadioCommand::Standby(id, LOCALIZER_KHZ));
    crew.open(approach("I09"));
    crew.tap(&Act::Open(choose_radio("KTST ILS 09", LOCALIZER_KHZ)));
    crew.tap(&Act::SendClose(tune(TunerId::Nav(1))));
    let radios = &crew.flier.suite.radios;
    assert_eq!(radios.nav[1].standby_khz, LOCALIZER_KHZ);
    // With one receiver there is no question.
    crew.flier.suite.aircraft.nav_receivers = 1;
    crew.unit.state.popups.clear();
    crew.open(approach("I09"));
    crew.tap(&Act::Send(tune(first)));
    assert_eq!(crew.flier.suite.radios.nav[0].standby_khz, LOCALIZER_KHZ);
    // A satellite approach has none.
    crew.open(approach("R09"));
    assert!(!crew.offers(|act| *act == Act::Send(tune(first))));
}

#[test]
fn with_an_external_navigator_no_frequency_is_offered() {
    let mut crew = Crew::aboard();
    let offered = |act: &Act| *act == Act::Open(choose_radio("KTST ILS 09", LOCALIZER_KHZ));
    crew.open(approach("I09"));
    assert!(!crew.offers(offered));
    crew.unit.state.popups.clear();
    crew.look();
    crew.open(Popup::Plan(PlanWindow::Navigator));
    crew.open(approach("I09"));
    assert!(!crew.offers(offered));
}

/// What the window of options `row` offers.
fn offered(crew: &mut Crew, row: &str) -> Vec<String> {
    crew.open(Popup::PfdOptions);
    let named = |choices: &Choices| choices.title == row;
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(choices)) if named(choices)));
    let Some(Popup::Choices(choices)) = crew.unit.state.popups.pop() else {
        panic!("{row} offers nothing");
    };
    let names = choices.options.into_iter().map(|(name, _)| name);
    names.collect()
}

#[test]
fn the_needle_and_the_pointers_follow_only_what_is_aboard() {
    let mut crew = alone();
    assert_eq!(offered(&mut crew, "CDI Source"), ["GPS", "LOC1", "VOR2"]);
    crew.flier.suite.aircraft.nav_receivers = 1;
    assert_eq!(offered(&mut crew, "CDI Source"), ["GPS", "LOC"]);
    let vloc = |crew: &mut Crew| {
        let mut offered = offered(crew, "Bearing Pointer 2");
        offered.retain(|name| name.starts_with("VLOC"));
        offered
    };
    assert_eq!(vloc(&mut crew), ["VLOC 1"]);
    let mut both = aboard(|_| {});
    let sources = ["GPS", "LOC1", "VOR2", "Internal GPS"];
    assert_eq!(offered(&mut both, "CDI Source"), sources);
    assert_eq!(vloc(&mut both), ["VLOC 1", "VLOC 2"]);
}
