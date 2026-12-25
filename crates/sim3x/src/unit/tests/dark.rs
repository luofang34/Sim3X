//! The display without power, and what the crew finds when it has started again.

use std::time::Duration;

use sim_glass::{Knob, UnitInput};

use super::crew::Crew;
use crate::unit::act::{Act, Popup};
use crate::unit::{HostTerrain, Key};
use sim3x_avionics::command::Command;

/// Whether anything at all stands on the screen.
fn is_lettered(crew: &Crew) -> bool {
    ["GPS", "MAP", "Databases", "Continue", "KTST", "COM", "XPDR"]
        .into_iter()
        .any(|text| crew.lettered(text) > 0)
}

#[test]
fn a_display_without_power_is_dark_and_takes_nothing() {
    let mut crew = Crew::aboard().over_ground();
    assert!(is_lettered(&crew) && crew.frame().maps().next().is_some());
    assert!(crew.flier.failures.switch("display-power", true));
    crew.pass(0.2);
    assert!(!is_lettered(&crew));
    assert!(crew.frame().maps().next().is_none());
    assert_eq!(crew.frame().brightness, 0.0);
    assert!(!crew.offers(|_| true), "nothing can be touched");
    let suite = &crew.flier.suite;
    for input in [
        UnitInput::Key(Key::Menu),
        UnitInput::HoldKey(Key::Nearest),
        UnitInput::Press(Knob::Left),
    ] {
        let now = Duration::from_secs(60);
        let asked = crew.unit.handle(&input, suite, &crew.flier.world, now);
        assert_eq!(asked, []);
    }
    crew.look();
    assert_eq!(crew.top(), None);
}

#[test]
fn a_display_that_started_again_begins_with_its_first_page() {
    let mut crew = Crew::aboard().over_ground();
    crew.open(Popup::PfdOptions);
    crew.flier.send(Command::RestartDisplay);
    crew.pass(10.0);
    assert!(!is_lettered(&crew));
    crew.pass(25.0);
    assert_eq!((crew.lettered("Continue"), crew.top()), (1, None));
    crew.tap(&Act::Continue);
    crew.pass(0.2);
    assert_eq!(crew.lettered("Continue"), 0);
    assert!(is_lettered(&crew));
    // What the host draws beneath it did not go with the power.
    assert_eq!(crew.unit.state.host.terrain, HostTerrain::Whole);
}
