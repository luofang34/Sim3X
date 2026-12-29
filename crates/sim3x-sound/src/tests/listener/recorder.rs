//! What is ordered for the recorder of the audio panel.

use super::*;

/// What the recorder plays is ordered as it was received, from where it was then, and after it what
/// the radio gives now.
#[test]
fn a_recording_is_heard_in_the_place_of_its_radio() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = following(&flier);
    flier.fault = |sensed| sensed.broadcasts[0].active = ACTIVE.to_vec();
    flier.fly(2.0);
    let live_s = flier.suite.sensed.uptime_s;
    flier.fault = |sensed| sensed.broadcasts[0].active.clear();
    flier.fly(5.0);
    orders(&mut listener, &flier);
    let mut from = |flier: &Flier| {
        let orders = orders(&mut listener, flier);
        orders.into_iter().find_map(|order| match order {
            Order::Receive {
                radio: 0,
                message,
                from_s,
            } => Some((message, from_s)),
            _ => None,
        })
    };
    assert_eq!(from(&flier), None);
    flier.send(Command::Radio(RadioCommand::PlayBack));
    flier.fly(FRAME_S);
    let (message, from_s) = from(&flier).unwrap();
    assert_eq!(message, Message::of(&ACTIVE));
    let began_s = live_s - 2.0;
    assert!((began_s..began_s + 0.2).contains(&from_s), "{from_s}");
    flier.fly(1.0);
    assert_eq!(from(&flier), None, "it goes on by itself");
    flier.fly(1.1);
    let (message, _) = from(&flier).unwrap();
    assert_eq!(message, None);
}

#[test]
fn the_recorder_beeps_once_for_every_press_that_finds_nothing() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = following(&flier);
    let mut beeps = |flier: &mut Flier, presses: u32| {
        for _ in 0..presses {
            flier.send(Command::Radio(RadioCommand::PlayBack));
        }
        flier.fly(FRAME_S);
        let volume = flier.suite.radios.com[0].volume;
        orders(&mut listener, flier).contains(&Order::Beeps(volume))
    };
    for presses in [0, 1, 0, 1] {
        assert_eq!(beeps(&mut flier, presses), presses > 0);
    }
}
