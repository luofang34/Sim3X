//! The windows over the pages.

use sim_glass::{Knob, Rect, Theme, pt};

use super::crew::Crew;
use super::painted::{Mark, Shape};
use crate::unit::Key;
use crate::unit::act::{
    Act, CardWindow, Entry, FieldPlace, Page, PlanWindow, PointFor, Popup, RadioWindow, SavePart,
    Setup, Tool,
};
use crate::unit::level::Level;
use crate::unit::popup;
use sim3x_avionics::command::{Command, Setting, TunerId};
use sim3x_avionics::navdata::ProcedureKind;
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral, Vertical};
use sim3x_avionics::suite::fms::{LegKind, NavigatorCommand, PlanCommand};
use sim3x_avionics::suite::settings::KnobAction;

/// Every window there is.
pub(super) fn all_windows() -> Vec<Popup> {
    let mut windows = vec![
        Popup::PfdOptions,
        Popup::MainMenu,
        Popup::PageMenu,
        Popup::SelectPage,
        Popup::ModeController,
        Popup::Timer,
        Popup::Audio,
        Popup::Radio(RadioWindow::Find(TunerId::Com(0))),
        Popup::Radio(RadioWindow::Find(TunerId::Nav(0))),
        Popup::Messages,
        Popup::Field(FieldPlace::Bar(0)),
        Popup::Field(FieldPlace::Page(0)),
        Popup::Emergency,
        Popup::SetupMenu,
        Popup::Direct,
        Popup::Vnav,
        Popup::Plan(PlanWindow::Point(0)),
        Popup::Plan(PlanWindow::Point(9)),
        Popup::Plan(PlanWindow::Approach),
        Popup::Plan(PlanWindow::Options(0)),
        Popup::Plan(PlanWindow::Stored(0)),
        Popup::WindowMenu,
        Popup::Procedures {
            airport: "KTST".to_owned(),
            kind: ProcedureKind::Approach,
        },
        Popup::Procedure {
            airport: "KTST".to_owned(),
            key: "I09".to_owned(),
        },
        Popup::LeanAssist,
        Popup::Find(PointFor::Look),
        crate::unit::popup::choose_radio("KTST  TWR", 118_300),
    ];
    let com = TunerId::Com(0);
    windows.extend(
        [
            RadioWindow::MoreRadios,
            RadioWindow::MoreIntercom,
            RadioWindow::Volume(Level::Com(0)),
            RadioWindow::Volume(Level::Intercom(2)),
            RadioWindow::Airport(com, "KTST".to_owned()),
            RadioWindow::Own(com),
        ]
        .map(Popup::Radio),
    );
    windows.extend(
        [
            Setup::DataBar,
            Setup::Display,
            Setup::Sound,
            Setup::Units,
            Setup::Time,
            Setup::Map,
            Setup::Position,
            Setup::Alarms,
            Setup::Airspace,
            Setup::Pfd,
            Setup::Transponder,
            Setup::Autopilot,
            Setup::Director,
            Setup::Navigation,
            Setup::Keyboard,
            Setup::Engine,
        ]
        .map(Popup::Setup),
    );
    windows.extend(all_tools().map(Popup::Tool));
    let card = [CardWindow::Plans, CardWindow::Points, CardWindow::Written];
    windows.extend(card.map(Popup::Card));
    windows
}

fn all_tools() -> [Tool; 11] {
    [
        Tool::StoredPlans,
        Tool::UserPoints,
        Tool::TrackLog,
        Tool::FlightLog,
        Tool::WeightBalance,
        Tool::Databases,
        Tool::More,
        Tool::CrewAlerts,
        Tool::FlowCalibration,
        Tool::SaveTrack(SavePart::Entire),
        Tool::SavedTrack(0),
    ]
}

#[test]
fn every_window_is_drawn_and_keeps_its_buttons_within_reach() {
    for split in [true, false] {
        let mut crew = Crew::aboard();
        crew.unit.state.split = split;
        for popup in all_windows() {
            crew.open(popup.clone());
            let focusable: Vec<Act> = crew.unit.focusable().map(|h| h.action.clone()).collect();
            for act in focusable {
                assert!(crew.offers(|other| *other == act), "{popup:?}: {act:?}");
            }
            // Nothing of the page beneath is reached beside the window.
            assert!(!crew.offers(|act| matches!(act, Act::Open(Popup::SelectPage))));
            crew.key(Key::Back);
            assert_eq!(crew.top(), None, "{popup:?}");
        }
    }
}

#[test]
fn a_window_ends_above_the_bar_of_the_page_and_a_page_of_its_own_covers_it() {
    let mut crew = Crew::aboard();
    let half = popup::area(&crew.flier.suite);
    let bar = half.split_bottom(crate::unit::page::BAR_H).1;
    let corners = |area: Rect| [pt(area.x, area.y), pt(area.right(), area.bottom())];
    let whole = |at: &[_]| corners(half).iter().all(|corner| at.contains(corner));
    for popup in all_windows() {
        crew.open(popup.clone());
        let marks = crew.painted();
        let filled = |mark: &&_| {
            let mark: &super::painted::Mark = mark;
            mark.shape == Shape::Filled && whole(&mark.at)
        };
        let names = crew.words("Cht");
        if popup::with_map(&crew.unit.state).is_some() {
            assert!(names.is_empty(), "{popup:?}");
        } else if popup::is_page(&popup) {
            assert!(marks.iter().rfind(filled).is_some(), "{popup:?}");
        } else {
            let veil = marks
                .iter()
                .rposition(|mark| filled(&mark) && mark.colour == Theme::VEIL);
            let over = &marks[veil.unwrap() + 1..];
            // Its body is the first of its colour; the buttons on it have the same.
            let window = over.iter().find(|mark| mark.colour == Theme::WINDOW);
            let low = window.iter().flat_map(|mark| &mark.at);
            let low = low.map(|at| at.y).fold(0.0, f32::max);
            assert!(low > 400.0 && low <= bar.y, "{popup:?} {low}");
            assert_eq!(names.len(), 1, "{popup:?}");
        }
        crew.unit.state.popups.clear();
    }
    // The flight instruments are never darkened.
    crew.unit.state.split = false;
    crew.open(Popup::MainMenu);
    let marks = crew.painted();
    let veiled = |mark: &&Mark| {
        mark.colour == Theme::VEIL && mark.covers(pt(300.0, 200.0)) && mark.covers(pt(900.0, 600.0))
    };
    assert_eq!(marks.iter().find(veiled).map(|mark| &mark.at), None);
}

#[test]
fn the_autopilot_is_engaged_and_its_modes_chosen_from_the_bar() {
    let mut crew = Crew::aboard();
    crew.tap(&Act::Open(Popup::ModeController));
    crew.tap(&Act::Send(Command::Afcs(AfcsKey::Autopilot)));
    assert!(crew.flier.suite.afcs.engaged);
    crew.tap(&Act::Send(Command::Afcs(AfcsKey::Nav)));
    crew.tap(&Act::Send(Command::Afcs(AfcsKey::Altitude)));
    let afcs = &crew.flier.suite.afcs;
    assert_eq!(
        (afcs.lateral, afcs.vertical),
        (Lateral::Gps, Vertical::Altitude)
    );
    crew.pass(120.0);
    let across = crew.flier.suite.fms.guidance.unwrap().across_nm.unwrap();
    assert!(across.abs() < 0.2, "{across}");
}

#[test]
fn an_approach_is_loaded_and_activated() {
    let mut crew = Crew::aboard();
    crew.at_navigator();
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Procedures { .. })));
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Procedure { .. })));
    crew.tap_on(|act| match act {
        Act::All(acts) => acts.iter().any(|act| {
            matches!(
                act,
                Act::Send(Command::Navigator(NavigatorCommand::Plan(
                    PlanCommand::Load { activate: true, .. }
                )))
            )
        }),
        _ => false,
    });
    assert!(crew.flier.suite.fms.approach_active());
    assert_eq!(crew.top(), Some(&Popup::Plan(PlanWindow::Navigator)));
}

#[test]
fn a_leg_is_activated_after_a_question() {
    let mut crew = Crew::aboard();
    crew.on_own_plan();
    crew.unit.state.show(Page::Plan);
    crew.look();
    crew.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    let leg = Act::Send(Command::Plan(PlanCommand::ActivateLeg(1)));
    crew.tap_on(|act| matches!(act, Act::Instead(Popup::Confirm { act, .. }) if **act == leg));
    crew.tap_on(|act| match act {
        Act::All(acts) => acts.contains(&leg),
        _ => false,
    });
    assert_eq!(crew.flier.suite.fms.active_index(), Some(1));
}

#[test]
fn direct_to_the_destination_and_back_to_the_plan() {
    let mut crew = Crew::aboard();
    crew.on_own_plan();
    crew.key(Key::DirectTo);
    crew.tap(&Act::Enter(Entry::Point(PointFor::Direct)));
    crew.enter("KTST");
    let direct = |act: &Act| match act {
        Act::All(acts) => acts
            .iter()
            .any(|act| matches!(act, Act::Send(Command::Plan(PlanCommand::DirectTo(..))))),
        Act::Send(Command::Plan(PlanCommand::DirectTo(..))) => true,
        _ => false,
    };
    crew.tap_on(direct);
    let leg = crew.flier.suite.fms.leg.clone().unwrap();
    assert_eq!(leg.to.ident(), "KTST");
    assert!(!matches!(leg.kind, LegKind::Plan(_)));
}

#[test]
fn a_disconnected_autopilot_is_acknowledged_on_the_glass_and_by_back() {
    let mut crew = Crew::aboard();
    let acknowledge = Act::Send(Command::Afcs(AfcsKey::Acknowledge));
    assert!(!crew.offers(|act| *act == acknowledge));
    for by_key in [false, true] {
        crew.flier.send(Command::Afcs(AfcsKey::Autopilot));
        crew.pass(1.0);
        crew.flier.servos.available = false;
        crew.pass(8.0);
        assert!(crew.flier.suite.afcs.disconnect.is_some());
        if by_key {
            crew.key(Key::Back);
        } else {
            crew.tap(&acknowledge);
        }
        assert_eq!(crew.flier.suite.afcs.disconnect, None);
        assert!(crew.unit.state.split, "the key does nothing else");
        crew.flier.servos.available = true;
        crew.pass(1.0);
    }
}

#[test]
fn the_inner_knob_banks_while_the_window_is_open_in_roll() {
    let mut crew = Crew::aboard();
    crew.flier.roll_deg = 15.0;
    crew.pass(0.1);
    crew.flier.send(Command::Afcs(AfcsKey::Autopilot));
    crew.pass(1.0);
    let bank = |crew: &Crew| crew.flier.suite.afcs.reference.roll_deg;
    let (heading, banked) = (crew.flier.suite.selections.heading_deg, bank(&crew));
    crew.open(Popup::ModeController);
    crew.turn(Knob::Left, true, 3);
    assert_eq!(bank(&crew), banked - 3.0, "to the right is less bank");
    crew.turn(Knob::Left, true, -2);
    assert_eq!(bank(&crew), banked - 1.0);
    assert_eq!(crew.flier.suite.selections.heading_deg, heading);
    crew.key(Key::Back);
    crew.turn(Knob::Left, true, 3);
    assert_ne!(crew.flier.suite.selections.heading_deg, heading);
}

#[test]
fn the_ring_of_the_other_knob_moves_the_reference_of_a_director_that_is_on() {
    let mut crew = Crew::aboard();
    let mut pfd = crew.flier.suite.settings.pfd;
    pfd.other_knob = KnobAction::DirectorBaro;
    crew.flier.send(Command::Set(Setting::Pfd(pfd)));
    crew.hold(Key::Back);
    let held = |crew: &Crew| crew.flier.suite.afcs.reference;
    let before = held(&crew);
    crew.turn(Knob::Right, true, 3);
    assert_eq!(held(&crew), before, "the director is off");
    for (mode, change) in [
        (AfcsKey::Director, [1.5, 0.0, 0.0]),
        (AfcsKey::VerticalSpeed, [0.0, 300.0, 0.0]),
        // To the right is faster, though the wheel lowers the nose for it.
        (AfcsKey::Airspeed, [0.0, 0.0, 3.0]),
    ] {
        crew.flier.send(Command::Afcs(mode));
        crew.pass(0.2);
        let before = held(&crew);
        crew.turn(Knob::Right, true, 3);
        let now = held(&crew);
        let moved = [
            now.pitch_deg - before.pitch_deg,
            now.vs_fpm - before.vs_fpm,
            now.ias_kt - before.ias_kt,
        ];
        let near = moved.iter().zip(change).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(near, "{mode:?} moved by {moved:?}");
    }
    let baro = crew.flier.suite.selections.baro_inhg;
    crew.turn(Knob::Right, false, 2);
    let turned = crew.flier.suite.selections.baro_inhg - baro;
    assert!(
        (turned - 0.02).abs() < 1e-6,
        "the outer ring sets the altimeter"
    );
}

#[test]
fn buttons_of_the_autopilot_that_would_do_nothing_are_dim() {
    let mut crew = Crew::aboard();
    crew.open(Popup::ModeController);
    let key = |key| Act::Send(Command::Afcs(key));
    let offers = |crew: &Crew, wanted: AfcsKey| crew.offers(|act| *act == key(wanted));
    assert!(offers(&crew, AfcsKey::Autopilot));
    // Nothing to adjust, and no descent planned.
    for nothing in [AfcsKey::Wheel(1), AfcsKey::Wheel(-1), AfcsKey::VerticalNav] {
        assert!(!offers(&crew, nothing), "{nothing:?}");
    }
    let colour = |crew: &Crew, word: &str| crew.words(word)[0].colour;
    assert_ne!(colour(&crew, "VNAV"), colour(&crew, "HDG"));
    crew.tap(&key(AfcsKey::Director));
    assert!(offers(&crew, AfcsKey::Wheel(1)) && offers(&crew, AfcsKey::Wheel(-1)));
    // As the figure has it: along the plan, which has no approach.
    crew.tap(&key(AfcsKey::Nav));
    assert_eq!(crew.flier.suite.afcs.lateral, Lateral::Gps);
    assert!(!offers(&crew, AfcsKey::Approach) && offers(&crew, AfcsKey::Heading));
    assert_ne!(colour(&crew, "APPR"), colour(&crew, "HDG"));
    crew.tap(&key(AfcsKey::Altitude));
    assert_eq!([crew.lettered("Higher"), crew.lettered("Lower")], [1, 1]);
    crew.tap(&key(AfcsKey::Airspeed));
    assert_eq!([crew.lettered("Slower"), crew.lettered("Faster")], [1, 1]);
}

/// The word of the button that lowers the nose stands on the button that does so.
#[test]
fn the_adjusting_buttons_of_the_autopilot_go_the_way_they_say() {
    let mut crew = Crew::aboard();
    crew.open(Popup::ModeController);
    for (key, buttons) in [
        (AfcsKey::Director, [("Up", 0.5), ("Down", -0.5)]),
        (AfcsKey::VerticalSpeed, [("Up", 100.0), ("Down", -100.0)]),
        (AfcsKey::Altitude, [("Higher", 10.0), ("Lower", -10.0)]),
        (AfcsKey::Airspeed, [("Slower", -1.0), ("Faster", 1.0)]),
    ] {
        let held = |crew: &Crew| {
            let held = crew.flier.suite.afcs.reference;
            match key {
                AfcsKey::VerticalSpeed => held.vs_fpm,
                AfcsKey::Altitude => held.altitude_ft,
                AfcsKey::Airspeed => held.ias_kt,
                _ => held.pitch_deg,
            }
        };
        crew.tap(&Act::Send(Command::Afcs(key)));
        for (word, change) in buttons {
            let before = held(&crew);
            let at = crew.words(word)[0].middle();
            crew.finger(&[at]);
            let turned = held(&crew) - before;
            assert!((turned - change).abs() < 1e-6, "{key:?} {word}: {turned}");
        }
    }
}
