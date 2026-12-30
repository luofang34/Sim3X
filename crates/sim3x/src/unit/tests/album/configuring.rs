//! The configuration mode.

use sim3x_avionics::aircraft::n642sp;
use sim3x_avionics::command::Command;
use sim3x_avionics::demo::Flier;
use sim3x_avionics::suite::configuration::ConfigurationCommand;

use super::super::crew::Crew;
use super::Shot;
use crate::unit::Key;
use crate::unit::act::{Act, Entry, NumberFor, Popup, Tool};

fn enter(crew: &mut Crew) {
    *crew = Crew::at_startup_of(Flier::touring_in(n642sp()));
    crew.hold(Key::Menu);
}

fn weigh(crew: &mut Crew) {
    enter(crew);
    let weight = ConfigurationCommand::EmptyWeight(1_712.5);
    crew.flier.send(Command::Configure(weight));
    crew.tap(&Act::Open(Popup::Tool(Tool::WeightConfiguration)));
}

pub(super) const SHOTS: &[Shot] = &[
    ("61-configuration-mode", enter),
    ("61-configuration-reboot", |crew| {
        enter(crew);
        crew.tap_on(|act| matches!(act, Act::Open(Popup::Confirm { .. })));
    }),
    ("61-configuration-weight", weigh),
    ("61-configuration-weight-keypad", |crew| {
        weigh(crew);
        let number = Entry::Number(NumberFor::EmptyWeight);
        crew.tap(&Act::Enter(number));
    }),
];
