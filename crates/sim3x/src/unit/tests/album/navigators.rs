//! The external navigator at its own controls, and what the display tells of it.

use sim3x_avionics::Command;
use sim3x_avionics::command::NavCommand;
use sim3x_avionics::sensed::NavigatorLink;
use sim3x_avionics::suite::fms::{PlanCommand, PlanSource, StoredCommand};

use super::super::crew::Crew;
use super::Shot;
use crate::unit::Key;
use crate::unit::act::{Act, Page, PlanWindow, Popup, Setup, Tool};
use crate::unit::planning::Worked;

fn theirs(crew: &mut Crew, command: PlanCommand) {
    crew.flier.send(Worked::Navigator.command(command));
}

/// Loads the approach from the west at the navigator, and opens its window.
fn with_approach(crew: &mut Crew, activate: bool) {
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: Some("ALPHA".to_owned()),
        activate,
    };
    theirs(crew, load);
    crew.at_navigator();
}

/// With the instruments over the whole screen and the navigator as `change` leaves it.
fn told(crew: &mut Crew, change: fn(&mut sim3x_avionics::sensed::Sensed)) {
    crew.hold(Key::Back);
    crew.flier.navigator = change;
    crew.pass(0.5);
}

/// The plan as a tablet sends it, the other way round.
fn receive(crew: &mut Crew) {
    let mut plan = crew.flier.suite.fms.plan.clone();
    plan.legs.reverse();
    let receive = PlanCommand::Receive(Box::new(plan));
    crew.flier.send(Command::Plan(receive));
    crew.look();
}

pub(super) const SHOTS: &[Shot] = &[
    ("48-navigator", Crew::at_navigator),
    ("48-navigator-menu", |crew| {
        crew.at_navigator();
        crew.key(Key::Menu);
    }),
    ("48-navigator-approach-loaded", |crew| {
        with_approach(crew, false)
    }),
    ("48-navigator-approach-menu", |crew| {
        with_approach(crew, true);
        theirs(crew, PlanCommand::VectorsToFinal);
        crew.key(Key::Menu);
    }),
    ("48-navigator-course-held", |crew| {
        crew.at_navigator();
        theirs(crew, PlanCommand::Obs(Some(95.0)));
    }),
    ("48-navigator-direct-to", |crew| {
        crew.at_navigator();
        crew.tap(&Act::Open(Popup::Direct));
    }),
    ("48-navigator-without-power", |crew| {
        crew.flier.navigator = |sensed| sensed.navigator.link = NavigatorLink::Silent;
        crew.pass(0.5);
        crew.at_navigator();
    }),
    ("48-navigator-message", |crew| {
        receive(crew);
        crew.at_navigator();
    }),
    ("48-navigator-plan-received", |crew| {
        receive(crew);
        crew.at_navigator();
        let received = Act::Open(Popup::Plan(PlanWindow::Received(Worked::Navigator)));
        crew.tap_on(|act| matches!(act, Act::All(acts) if acts.contains(&received)));
    }),
    ("48-plan-received", |crew| {
        crew.on_own_plan();
        receive(crew);
    }),
    ("48-hsi-reverted", |crew| {
        told(crew, |sensed| {
            sensed.navigator.link = NavigatorLink::Silent;
        });
    }),
    ("48-hsi-message", |crew| {
        told(crew, |sensed| sensed.navigator.message = true);
    }),
    ("48-hsi-integrity-lost", |crew| {
        told(crew, |sensed| {
            let fixes = [&mut sensed.gps, &mut sensed.navigator.fix];
            for fix in fixes.into_iter().flatten() {
                fix.integrity_lost = true;
            }
        });
    }),
    ("48-messages-reverted", |crew| {
        crew.flier.navigator = |sensed| sensed.navigator.link = NavigatorLink::Silent;
        crew.pass(0.5);
        crew.open(Popup::Messages);
    }),
    ("48-cdi-sources", |crew| {
        crew.hold(Key::Back);
        crew.key(Key::Menu);
        crew.tap(&Act::Send(Command::Nav(NavCommand::NextSource)));
    }),
    ("48-scale-is-the-navigators", |crew| {
        crew.open(Popup::Setup(Setup::Pfd));
    }),
    ("48-menu-plan-external", |crew| {
        crew.unit.state.show(Page::Plan);
        crew.key(Key::Menu);
    }),
    ("48-stored-plan-external", |crew| {
        let save = PlanCommand::Stored(StoredCommand::Save(None));
        crew.flier.send(Command::Plan(save));
        crew.open(Popup::Tool(Tool::StoredPlans));
        crew.tap(&Act::Open(Popup::Plan(PlanWindow::Options(0))));
    }),
    ("48-vnav-menu", |crew| {
        let source = PlanCommand::Source(PlanSource::Navigator);
        crew.flier.send(Command::Plan(source));
        super::super::descents::asked(crew, "1500");
        crew.key(Key::Menu);
    }),
];
