//! A descent, from its window to the plan page.

use sim3x_avionics::command::{Command, VnavCommand};
use sim3x_avionics::demo::FIELD;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::fms::{PlanCommand, PlanSource};
use sim3x_avionics::suite::vnav::VnavPath;

use super::crew::Crew;
use crate::unit::Key;
use crate::unit::act::{Act, Entry, NumberFor, Page, Popup};
use crate::unit::planning::Worked;

/// Asks the window for an altitude at the last waypoint.
pub(super) fn asked(crew: &mut Crew, altitude_ft: &str) {
    crew.open(Popup::Vnav);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::VnavAltitude)));
    crew.enter(altitude_ft);
}

fn path(crew: &Crew) -> Option<VnavPath> {
    crew.flier.suite.vnav.path
}

fn offers(crew: &Crew, command: VnavCommand) -> bool {
    let row = Act::SendClose(Command::Vnav(command));
    crew.offers(|act| *act == row)
}

/// The times that are blank, and those to the descent.
fn blank(crew: &mut Crew) -> bool {
    crew.unit.state.popups.clear();
    crew.unit.state.show(Page::Plan);
    crew.look();
    assert_eq!(crew.lettered("VNAV ETE"), 1);
    crew.lettered("__:__") > 0
}

#[test]
fn a_descent_is_captured_and_cancelled_from_the_menu_of_its_window() {
    for source in [PlanSource::Navigator, PlanSource::Internal] {
        let mut crew = Crew::aboard();
        crew.flier.send(Command::Plan(PlanCommand::Source(source)));
        crew.pass(0.2);
        crew.open(Popup::Vnav);
        crew.key(Key::Menu);
        assert!(!offers(&crew, VnavCommand::Set(None)), "nothing to cancel");
        crew.unit.state.popups.clear();
        asked(&mut crew, "1500");
        crew.key(Key::Menu);
        assert_eq!(crew.lettered("Cancel VNAV Profile"), 1, "{source:?}");
        assert!(!crew.flier.suite.vnav.following(), "it lies ahead");
        let capture = Act::SendClose(Command::Vnav(VnavCommand::Capture));
        assert!(crew.is_called(|act| *act == capture, "Capture VNAV Profile"));
        crew.tap(&capture);
        let centred = path(&crew).unwrap().above_ft.unwrap();
        assert!(centred.abs() < 10.0, "{centred}");
        crew.key(Key::Menu);
        crew.tap(&Act::SendClose(Command::Vnav(VnavCommand::Set(None))));
        assert!(path(&crew).is_none() && crew.flier.suite.vnav.profile.is_none());
    }
}

#[test]
fn the_window_of_a_descent_has_its_rate_and_the_switch_of_its_messages() {
    let mut crew = Crew::aboard();
    asked(&mut crew, "1500");
    let rate = Act::Enter(Entry::Number(NumberFor::VnavRate));
    assert!(crew.is_row_of(|act| *act == rate, "Profile"));
    crew.tap(&rate);
    crew.enter("700");
    let profile = crew.flier.suite.vnav.profile.clone().unwrap();
    assert!((profile.rate_fpm - 700.0).abs() < 0.01);
    assert!((profile.altitude_ft - 1_500.0).abs() < 0.01);
    for _ in 0..2 {
        let on = crew.flier.suite.vnav.messages;
        let turn = Act::Send(Command::Vnav(VnavCommand::Messages(!on)));
        assert!(crew.is_row_of(|act| *act == turn, "VNAV Messages"));
        crew.tap(&turn);
        assert_eq!(crew.flier.suite.vnav.messages, !on);
    }
}

#[test]
fn an_altitude_is_counted_from_a_waypoint_of_known_height_only() {
    let mut crew = Crew::aboard();
    let above = |act: &Act| {
        let set = |command: &Command| match command {
            Command::Vnav(VnavCommand::Set(Some(profile))) => profile.above_waypoint,
            _ => false,
        };
        matches!(act, Act::SendClose(command) if set(command))
    };
    let reference = |act: &Act| matches!(act, Act::Open(Popup::Choices(choices)) if choices.title == "Reference");
    asked(&mut crew, "1000");
    let plan = crew.flier.suite.fms.plan.clone();
    let last = plan.points().last().unwrap();
    assert!(last.elevation_ft.is_some());
    crew.tap_on(reference);
    crew.tap_on(above);
    let target = path(&crew).unwrap().target_ft;
    let field = last.elevation_ft.unwrap();
    assert!((target - field - 1_000.0).abs() < 0.1, "{target} {field}");
    // The first waypoint is a mark on the ground whose height nobody told.
    let first = plan.points().next().unwrap();
    assert!(first.elevation_ft.is_none());
    crew.tap_on(
        |act| matches!(act, Act::Open(Popup::Choices(choices)) if choices.title == "Waypoint"),
    );
    crew.choose(&first.ident);
    let profile = crew.flier.suite.vnav.profile.clone().unwrap();
    assert_eq!(profile.waypoint, first.ident);
    assert!(!profile.above_waypoint);
    crew.tap_on(reference);
    assert!(!crew.offers(above));
}

#[test]
fn the_plan_page_tells_the_time_to_a_descent_until_it_is_near() {
    let mut crew = Crew::aboard();
    assert!(blank(&mut crew), "without a descent");
    // Straight towards the field, from thirty miles away.
    crew.flier.at = FIELD.moved(270.0, 30.0);
    crew.flier.heading_true = 90.0;
    let field = crew.flier.world.named("KTST", crew.flier.at).remove(0);
    let direct = PlanCommand::DirectTo(Box::new(field), None);
    crew.flier.send(Worked::Navigator.command(direct));
    crew.pass(0.3);
    asked(&mut crew, "1500");
    assert!(path(&crew).unwrap().to_descent_s.unwrap() > 60.0);
    assert!(!blank(&mut crew));
    assert!(crew.flier.fly_until(1_500.0, |f| f.suite.vnav.following()));
    assert!(blank(&mut crew));
}
