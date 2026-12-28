//! Radios that tell themselves what they give to the audio panel.

use sim3x_avionics::sensed::{Morse, RadioAudio, Speech};

use super::*;

/// The wires from a radio to the audio panel are whole while its line to the display is not.
#[test]
fn a_radio_that_the_display_does_not_hear_is_heard_by_what_it_tells() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = Listener::default();
    flier.send(Command::Radio(RadioCommand::Hear(TunerId::Nav(0), true)));
    assert!(flier.failures.switch("radio1-link", true));
    flier.fault = |sensed| {
        sensed.broadcasts[0].active = ACTIVE.to_vec();
        sensed.audio[0] = Some(RadioAudio {
            speech: Some(Speech {
                volume: 0.3,
                receives: true,
                monitors: false,
                has_noise: false,
            }),
            morse: Some(Morse {
                volume: 0.4,
                ident: Some("ABC".into()),
            }),
        });
    };
    flier.fly(FRAME_S);
    let sensed = &flier.suite.sensed;
    assert_eq!((sensed.com_receiving[0], &sensed.nav[0]), (false, &None));
    let given = orders(&mut listener, &flier);
    assert_eq!(received(&given)[0], (0, Message::of(&ACTIVE)));
    let held = held(&given).unwrap();
    assert_eq!(held.radios[0].voice, 0.3);
    assert_eq!(held.stations[0], Some(Station::new("ABC", 0.4)));
}
