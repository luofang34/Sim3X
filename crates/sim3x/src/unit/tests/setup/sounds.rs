//! What is heard, as it is set up.

use sim3x_avionics::suite::settings::SoundSetup;

use super::Crew;
use crate::unit::act::{Popup, Setup};

/// Each switch by its name: it changes what it is called, and nothing else.
#[test]
fn the_sounds_are_turned_on_and_off() {
    let mut crew = Crew::aboard();
    crew.open(Popup::Setup(Setup::Sound));
    let all = crew.flier.suite.settings.sound;
    let less = |change: fn(&mut SoundSetup)| {
        let mut less = all;
        change(&mut less);
        less
    };
    for (name, quiet) in [
        (
            "Traffic N/A Alert",
            less(|sound| sound.traffic_lost = false),
        ),
        ("Altitude Alert", less(|sound| sound.altitude = false)),
        ("Minimums Alert", less(|sound| sound.minimums = false)),
    ] {
        for (choice, after) in [("Disabled", quiet), ("Enabled", all)] {
            let row = crew.words(name)[0].middle();
            let mut buttons = crew.words(choice);
            // The buttons stand in the row of their name.
            buttons.retain(|word| (word.middle().y - row.y).abs() < 30.0);
            assert_eq!(buttons.len(), 1, "{name}");
            crew.finger(&[buttons[0].middle()]);
            assert_eq!(crew.flier.suite.settings.sound, after, "{name} {choice}");
        }
    }
}
