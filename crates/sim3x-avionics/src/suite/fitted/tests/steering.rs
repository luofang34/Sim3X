//! An autopilot of another maker, which follows the heading it is told.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::aircraft::GlideControl;
use crate::command::{Command, NavCommand, Select};
use crate::demo::{Flier, point};
use crate::navdata::PointKind;
use crate::refusal::Refusal;
use crate::sensed::failures::Failure;
use crate::suite::afcs::{Afcs, AfcsKey};
use crate::suite::emergency_glide::GlideCommand;
use crate::suite::fms::{PlanCommand, PlanEdit};
use crate::suite::nav::NavSource;

/// West of a field, with the plan leading there over two points.
fn on_the_way() -> Flier {
    let mut flier = Flier::at(275.0, 34.0, 60.0);
    flier.suite.aircraft.fitted.other_autopilot = true;
    flier.suite.afcs = Afcs::of(&flier.suite.aircraft);
    for (ident, nm) in [("ALPHA", 34.0), ("BRAVO", 20.0), ("KTST", 0.0)] {
        let to = Box::new(point(ident, PointKind::Fix, 270.0, nm));
        let insert = PlanEdit::Insert(usize::MAX, to);
        flier.send(Command::Plan(PlanCommand::Edit(insert)));
    }
    flier.fly(0.1);
    flier
}

fn steer_by_gps(flier: &mut Flier) {
    flier.send(Command::Select(Select::GpsSteering(true)));
}

/// Flies for `seconds` with an autopilot that banks a degree for each degree it is told.
fn fly_as_told(flier: &mut Flier, seconds: u32) {
    for _ in 0..seconds * 5 {
        let turn = flier.suite.turn_command_deg().unwrap();
        flier.hands = Some([turn.clamp(-20.0, 20.0), 2.0]);
        flier.fly(0.2);
    }
}

#[test]
fn it_flies_the_selected_heading_and_with_gps_steering_the_plan() {
    let mut flier = on_the_way();
    flier.wind = [18.0, 0.0];
    flier.send(Command::Select(Select::Heading(130.0)));
    fly_as_told(&mut flier, 40);
    let heading = |flier: &Flier| flier.suite.sensed.attitude.unwrap().heading_deg.unwrap();
    assert!((heading(&flier) - 130.0).abs() < 1.0);
    steer_by_gps(&mut flier);
    fly_as_told(&mut flier, 400);
    let across = flier.suite.fms.guidance.unwrap().across_nm.unwrap();
    assert!(across.abs() < 0.05, "{across} miles beside the leg");
    assert!((heading(&flier) - 130.0).abs() > 10.0);
    let bug = flier.suite.selections.heading_deg;
    assert!((bug - 130.0).abs() < 0.1, "the bug stays where it was put");
}

#[test]
fn without_guidance_it_is_told_to_fly_straight_on() {
    let mut flier = on_the_way();
    flier.send(Command::Select(Select::Heading(130.0)));
    steer_by_gps(&mut flier);
    assert!(flier.suite.gps_turn_deg().unwrap().abs() > 1.0);
    let told = |flier: &Flier| (flier.suite.gps_turn_deg(), flier.suite.turn_command_deg());
    flier.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    assert_eq!(told(&flier), (None, Some(0.0)));
    flier.send(Command::Nav(NavCommand::Source(NavSource::Gps)));
    assert!(told(&flier).0.is_some());
    flier.send(Command::Plan(PlanCommand::Clear));
    flier.fly(0.2);
    assert_eq!(told(&flier), (None, Some(0.0)));
    flier.send(Command::Select(Select::GpsSteering(false)));
    assert!(told(&flier).1.unwrap() > 1.0, "it follows the bug again");
}

#[test]
fn the_display_then_flies_nothing_itself() {
    let mut flier = on_the_way();
    let does = |flier: &Flier| {
        let afcs = &flier.suite.afcs;
        (afcs.shown(), afcs.servo_commands())
    };
    let still = does(&flier);
    for key in [AfcsKey::Autopilot, AfcsKey::Director, AfcsKey::Level] {
        assert!(!flier.suite.would_take(key));
        assert_eq!(flier.ask(Command::Afcs(key)), Err(Refusal::NotInstalled));
    }
    flier.suite.aircraft.navigators.emergency_glide = GlideControl::Switch;
    flier.fly(6.0);
    flier.send(Command::EmergencyGlide(GlideCommand::Activate));
    flier.fly(1.0);
    assert!(flier.suite.emergency_glide.active.is_some());
    assert_eq!(does(&flier), still);
    let named = |flier: &Flier, name: &str| {
        let cells = flier.suite.log_row().cells.into_iter();
        let names = cells.map(|cell| cell.name).filter(|n| n.contains(name));
        names.collect::<Vec<String>>().len()
    };
    assert_eq!(named(&flier, "Autopilot"), 0);
    let servos = [Failure::RollServo, Failure::PitchServo, Failure::PitchTrim];
    let aboard = |flier: &Flier| {
        let of_ours = servos.iter().filter(|f| f.is_aboard(&flier.suite.aircraft));
        of_ours.count()
    };
    assert_eq!(aboard(&flier), 0);
    flier.suite.aircraft.fitted.other_autopilot = false;
    assert_eq!((aboard(&flier), named(&flier, "Autopilot")), (3, 1));
    let steering = Command::Select(Select::GpsSteering(true));
    assert_eq!(flier.ask(steering), Err(Refusal::NotInstalled));
    assert_eq!(flier.suite.turn_command_deg(), None);
}
