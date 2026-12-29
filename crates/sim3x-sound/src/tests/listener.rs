//! What is ordered for what the avionics do.

use std::vec::Vec;

use sim3x_avionics::Command;
use sim3x_avionics::command::{AudioSwitch, RadioCommand, Select, TunerId};
use sim3x_avionics::demo::{Flier, STEP_S};
use sim3x_avionics::sensed::Word;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::alerts::{Alerts, Sound};
use sim3x_avionics::suite::radios::AudioKey;

use crate::{Held, LetGo, Levels, Listener, Marker, Message, Order, Stalling, Station};

mod wires;

/// How often the avionics are listened to: at every second of their steps, so that they fly for as
/// long as the sound lasts.
const FRAME_S: f64 = 2.0 * STEP_S;

/// The orders for `flier` as it is now, all of them taken.
fn orders(listener: &mut Listener, flier: &Flier) -> Vec<Order> {
    let mut orders = Vec::new();
    listener.hear(1, &flier.suite, 1.0, |order| {
        orders.push(order);
        true
    });
    orders
}

fn played(orders: &[Order]) -> Vec<Sound> {
    let played = orders.iter().filter_map(|order| match order {
        Order::Play(sound) => Some(*sound),
        _ => None,
    });
    played.collect()
}

fn held(orders: &[Order]) -> Option<Held> {
    orders.iter().rev().find_map(|order| match order {
        Order::Hold(held) => Some(*held),
        _ => None,
    })
}

/// A listener that has followed `flier` until now.
fn following(flier: &Flier) -> Listener {
    let mut listener = Listener::default();
    orders(&mut listener, flier);
    listener
}

#[test]
fn a_flight_to_an_altitude_is_heard_once_whatever_the_frames() {
    for frames in [1, 7, 60] {
        let mut flier = Flier::at(270.0, 20.0, 90.0);
        let mut listener = following(&flier);
        flier.send(Command::Select(Select::Altitude(
            flier.altitude_ft + 1_500.0,
        )));
        flier.hands = Some([0.0, 8.0]);
        flier.thrust = 3.0;
        let mut sounds = Vec::new();
        for _ in 0..(200.0 / FRAME_S) as u32 / frames {
            flier.fly(FRAME_S * f64::from(frames));
            sounds.extend(played(&orders(&mut listener, &flier)));
        }
        let queued: Vec<Sound> = flier.suite.alerts.sounds.iter().map(|(_, s)| *s).collect();
        assert_eq!(sounds, queued, "{frames} steps a frame");
        assert!(sounds.contains(&Sound::Altitude));
    }
}

#[test]
fn what_was_queued_before_it_listened_is_not_heard() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.suite.alerts.play(Sound::Traffic);
    let mut listener = Listener::default();
    assert_eq!(played(&orders(&mut listener, &flier)), []);
    flier.suite.alerts.play(Sound::Minimums);
    assert_eq!(played(&orders(&mut listener, &flier)), [Sound::Minimums]);
}

#[test]
fn what_cannot_be_taken_now_is_ordered_the_next_time() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = following(&flier);
    let queued = [Sound::Traffic, Sound::Minimums, Sound::FiveHundred];
    for sound in queued {
        flier.suite.alerts.play(sound);
    }
    let mut taken = Vec::new();
    for _ in 0..3 {
        let mut room = 1;
        listener.hear(1, &flier.suite, 1.0, |order| match order {
            Order::Play(sound) if room > 0 => {
                room -= 1;
                taken.push(sound);
                true
            }
            _ => false,
        });
    }
    assert_eq!(taken, queued);
    assert_eq!(played(&orders(&mut listener, &flier)), []);
}

#[test]
fn serial_numbers_may_begin_again_from_zero() {
    let flier = Flier::at(270.0, 20.0, 90.0);
    let mut suite = flier.suite.clone();
    // The number of the last sound is private to the alerts, and the last of their fields:
    // written down and read again with another number, it is as after a very long flight.
    let mut written = postcard::to_stdvec(&Alerts::default()).unwrap();
    assert_eq!(written.pop(), Some(0));
    written.extend(postcard::to_stdvec(&(u32::MAX - 1)).unwrap());
    suite.alerts = postcard::from_bytes(&written).unwrap();
    assert_eq!(suite.alerts.last_serial(), u32::MAX - 1);
    let mut listener = Listener::default();
    listener.hear(1, &suite, 1.0, |_| true);
    let mut sounds = Vec::new();
    for sound in [Sound::Traffic, Sound::Minimums, Sound::FiveHundred] {
        suite.alerts.play(sound);
        listener.hear(1, &suite, 1.0, |order| {
            sounds.extend(played(&[order]));
            true
        });
    }
    assert_eq!(
        sounds,
        [Sound::Traffic, Sound::Minimums, Sound::FiveHundred]
    );
    assert_eq!(suite.alerts.last_serial(), 1);
}

#[test]
fn avionics_taken_back_in_time_are_heard_from_there_on() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let checkpoint = flier.suite.clone();
    let mut listener = following(&flier);
    for _ in 0..5 {
        flier.fly(FRAME_S);
        flier.suite.alerts.play(Sound::Traffic);
    }
    assert_eq!(played(&orders(&mut listener, &flier)).len(), 5);
    flier.suite = checkpoint;
    flier.uptime_s = flier.suite.sensed.uptime_s;
    assert_eq!(played(&orders(&mut listener, &flier)), []);
    flier.fly(FRAME_S);
    flier.suite.alerts.play(Sound::Minimums);
    assert_eq!(played(&orders(&mut listener, &flier)), [Sound::Minimums]);
}

#[test]
fn the_past_of_other_avionics_is_not_heard() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = following(&flier);
    flier.fly(1.0);
    flier.suite.alerts.play(Sound::Traffic);
    let mut sounds = Vec::new();
    listener.hear(2, &flier.suite, 1.0, |order| {
        sounds.extend(played(&[order]));
        true
    });
    assert_eq!(sounds, []);
}

#[test]
fn what_was_missed_for_long_is_not_told_late() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = following(&flier);
    flier.suite.alerts.play(Sound::Minimums);
    flier.fly(30.0);
    assert_eq!(played(&orders(&mut listener, &flier)), []);
    flier.suite.alerts.play(Sound::Traffic);
    assert_eq!(played(&orders(&mut listener, &flier)), [Sound::Traffic]);
}

#[test]
fn an_autopilot_that_drops_out_is_held_until_it_is_acknowledged() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.fly(20.0);
    assert!(flier.suite.afcs.is_engaged());
    let mut listener = following(&flier);
    flier.fault = |sensed| sensed.attitude = None;
    flier.fly(FRAME_S);
    assert_eq!(
        flier.suite.afcs.disconnected().map(|how| how.by_itself),
        Some(true)
    );
    let first = orders(&mut listener, &flier);
    assert!(!played(&first).contains(&Sound::Disconnect));
    assert_eq!(held(&first).unwrap().disconnect, Some(LetGo::ByItself));
    for _ in 0..60 {
        flier.fly(1.0);
        orders(&mut listener, &flier);
    }
    flier.fly(FRAME_S);
    let later = held(&orders(&mut listener, &flier)).unwrap();
    assert_eq!(later.disconnect, Some(LetGo::ByItself));
    flier.send(Command::Afcs(AfcsKey::Disconnect));
    flier.fly(FRAME_S);
    let after = held(&orders(&mut listener, &flier)).unwrap();
    assert_eq!(after.disconnect, None);
}

#[test]
fn an_autopilot_let_go_by_hand_is_held_and_silenced_by_the_next_press() {
    // The button on the yoke, the key, or a touch of the letters AP.
    for answer in [
        AfcsKey::Disconnect,
        AfcsKey::Autopilot,
        AfcsKey::Acknowledge,
    ] {
        let mut flier = Flier::at(270.0, 20.0, 90.0);
        flier.send(Command::Afcs(AfcsKey::Autopilot));
        flier.fly(20.0);
        let mut listener = following(&flier);
        flier.send(Command::Afcs(AfcsKey::Disconnect));
        flier.fly(FRAME_S);
        let first = orders(&mut listener, &flier);
        assert!(played(&first).is_empty());
        assert_eq!(held(&first).unwrap().disconnect, Some(LetGo::ByHand));
        flier.send(Command::Afcs(answer));
        flier.fly(FRAME_S);
        let next = orders(&mut listener, &flier);
        let silenced = held(&next).unwrap().disconnect.is_none();
        assert!(silenced, "{answer:?}");
    }
}

#[test]
fn a_marker_beacon_is_heard_when_it_is_listened_to() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| sensed.marker = Some(1);
    flier.fly(FRAME_S);
    let mut listener = Listener::default();
    let marker =
        |listener: &mut Listener, flier: &Flier| held(&orders(listener, flier)).unwrap().marker;
    assert_eq!(marker(&mut listener, &flier), None);
    flier.send(Command::Radio(RadioCommand::Audio(AudioSwitch::Marker)));
    flier.fly(FRAME_S);
    assert_eq!(marker(&mut listener, &flier), Some(Marker::Middle));
}

#[test]
fn a_station_is_identified_while_it_is_received_and_listened_to() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = Listener::default();
    let mut stations = |flier: &mut Flier, command| {
        flier.send(Command::Radio(command));
        flier.fly(FRAME_S);
        held(&orders(&mut listener, flier)).unwrap().stations
    };
    let second = TunerId::Nav(1);
    let tuned = stations(&mut flier, RadioCommand::Active(second, 114_100));
    assert_eq!(tuned, [None; 2], "it is received, and nobody listens");
    let heard = stations(&mut flier, RadioCommand::Hear(second, true));
    let volume = flier.suite.radios.nav[1].volume;
    assert_eq!(heard, [None, Some(Station::new("TSV", volume))]);
    let quieter = stations(&mut flier, RadioCommand::Volume(second, 0.2));
    assert_eq!(quieter, [None, Some(Station::new("TSV", 0.2))]);
    let away = stations(&mut flier, RadioCommand::Active(second, 109_000));
    assert_eq!(away, [None; 2], "no station answers there");
}

#[test]
fn an_open_squelch_is_heard_while_nobody_is_received() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = Listener::default();
    let mut noise = |flier: &mut Flier, commands: &[RadioCommand]| {
        for command in commands {
            flier.send(Command::Radio(command.clone()));
        }
        flier.fly(FRAME_S);
        let radios = held(&orders(&mut listener, flier)).unwrap().radios;
        radios.map(|radio| radio.noise)
    };
    let [first, second] = [0, 1].map(TunerId::Com);
    let volume = flier.suite.radios.com[0].volume;
    assert_eq!(noise(&mut flier, &[]), [0.0; 2]);
    let open = [first, second].map(|radio| RadioCommand::Squelch(radio, true));
    let one = noise(&mut flier, &open);
    assert_eq!(one, [volume, 0.0], "nobody listens to the other");
    let both = [
        RadioCommand::Hear(second, true),
        RadioCommand::Volume(second, 0.3),
    ];
    assert_eq!(noise(&mut flier, &both), [volume, 0.3]);
    flier.fault = |sensed| sensed.com_receiving = [true, false];
    assert_eq!(noise(&mut flier, &[]), [0.0, 0.3]);
    flier.fault = |_| {};
    let closed = noise(&mut flier, &[RadioCommand::Squelch(first, false)]);
    assert_eq!(closed, [0.0, 0.3]);
}

#[test]
fn the_angle_of_attack_is_told_from_the_caution_to_the_stall_warning_and_in_the_air_only() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = Listener::default();
    let mut stalling = |flier: &mut Flier, fault| {
        flier.fault = fault;
        flier.fly(FRAME_S);
        held(&orders(&mut listener, flier)).unwrap().stalling
    };
    assert_eq!(stalling(&mut flier, |_| {}), None);
    let below = stalling(&mut flier, |sensed| angle(sensed, 0.71));
    assert_eq!(below, None);
    let caution = stalling(&mut flier, |sensed| angle(sensed, 0.725));
    assert!(matches!(caution, Some(Stalling::Near(part)) if part < 0.1));
    let nearer = stalling(&mut flier, |sensed| angle(sensed, 0.845));
    assert!(matches!(nearer, Some(Stalling::Near(part)) if part > 0.8));
    // The warning comes well before the wing stalls.
    let warning = stalling(&mut flier, |sensed| angle(sensed, 0.85));
    assert_eq!(warning, Some(Stalling::Now));
    let parked = stalling(&mut flier, |sensed| {
        angle(sensed, 1.05);
        sensed.on_ground = true;
    });
    assert_eq!(parked, None);
}

fn angle(sensed: &mut sim3x_avionics::sensed::Sensed, part: f64) {
    if let Some(air) = &mut sensed.air {
        air.aoa = Some(part);
    }
}

#[test]
fn avionics_that_stand_still_hold_no_tone() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fly(FRAME_S);
    let mut listener = following(&flier);
    assert_eq!(held(&orders(&mut listener, &flier)), None);
    flier.fly(FRAME_S);
    assert!(held(&orders(&mut listener, &flier)).is_some());
}

#[test]
fn volumes_are_ordered_when_they_change() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = Listener::default();
    let levels = |orders: &[Order]| {
        orders.iter().find_map(|order| match order {
            Order::Level(levels) => Some(*levels),
            _ => None,
        })
    };
    let first = levels(&orders(&mut listener, &flier));
    let messages = flier.suite.settings.sound.messages;
    assert_eq!(
        first,
        Some(Levels {
            alerts: 1.0,
            messages
        })
    );
    assert_eq!(levels(&orders(&mut listener, &flier)), None);
    flier.suite.settings.sound.messages = 0.25;
    let changed = levels(&orders(&mut listener, &flier)).unwrap();
    assert!((changed.messages - 0.25).abs() < f32::EPSILON);
}

/// What each radio is ordered to receive now.
fn received(orders: &[Order]) -> Vec<(u8, Option<Message>)> {
    let received = orders.iter().filter_map(|order| match order {
        Order::Receive { radio, message, .. } => Some((*radio, *message)),
        _ => None,
    });
    received.collect()
}

const ACTIVE: [Word; 2] = [Word::Letter('A'), Word::Digit(1)];
const STANDBY: [Word; 2] = [Word::Letter('B'), Word::Digit(2)];

#[test]
fn a_broadcast_is_given_while_it_is_received() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = Listener::default();
    let first = TunerId::Com(0);
    let mut now = |flier: &mut Flier| {
        flier.fly(FRAME_S);
        orders(&mut listener, flier)
    };
    assert_eq!(received(&now(&mut flier)), [(0, None), (1, None)]);
    assert_eq!(received(&now(&mut flier)), [], "it is ordered once");

    // The standby frequency is given only while it is listened to, and gives way.
    flier.fault = |sensed| sensed.broadcasts[0].standby = STANDBY.to_vec();
    assert_eq!(received(&now(&mut flier)), []);
    flier.send(Command::Radio(RadioCommand::Monitor(first, true)));
    let monitored = received(&now(&mut flier));
    assert_eq!(monitored, [(0, Message::of(&STANDBY))]);
    flier.fault = |sensed| {
        sensed.com_receiving[0] = true;
        sensed.broadcasts[0].standby = STANDBY.to_vec();
        sensed.broadcasts[0].active = ACTIVE.to_vec();
    };
    assert_eq!(
        received(&now(&mut flier)),
        [(0, Message::of(&ACTIVE))],
        "the active frequency goes first"
    );
}

#[test]
fn the_other_radio_falls_silent_while_the_one_in_use_receives() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = Listener::default();
    let mut radios = |flier: &mut Flier| {
        flier.fly(FRAME_S);
        held(&orders(&mut listener, flier)).unwrap().radios
    };
    flier.fault = |sensed| sensed.com_receiving = [true; 2];
    let second = TunerId::Com(1);
    flier.send(Command::Radio(RadioCommand::Hear(second, true)));
    let volume = flier.suite.radios.com[1].volume;
    assert_eq!(radios(&mut flier)[1].voice, volume);
    let mute = RadioCommand::Audio(AudioSwitch::MonitorMute);
    flier.send(Command::Radio(mute));
    assert_eq!(radios(&mut flier)[1].voice, 0.0);
    flier.fault = |sensed| sensed.com_receiving = [false, true];
    assert_eq!(radios(&mut flier)[1].voice, volume);

    // Each has a side of its own when that is asked for.
    assert_eq!(radios(&mut flier).map(|radio| radio.from_deg), [None; 2]);
    let sides = RadioCommand::Audio(AudioSwitch::Radio3d);
    flier.send(Command::Radio(sides));
    let sides = radios(&mut flier).map(|radio| radio.from_deg);
    assert_eq!(sides, [Some(-30.0), Some(30.0)]);
}

#[test]
fn the_recording_is_asked_for_with_every_press() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = following(&flier);
    let mut asked = |flier: &mut Flier, presses: u32| {
        for _ in 0..presses {
            flier.send(Command::Radio(RadioCommand::PlayBack));
        }
        flier.fly(FRAME_S);
        orders(&mut listener, flier).contains(&Order::PlayBack)
    };
    assert!(!asked(&mut flier, 0));
    assert!(asked(&mut flier, 1));
    assert!(!asked(&mut flier, 0));
    assert!(asked(&mut flier, 1));
}

/// The recorder follows the radio that is talked on otherwise.
#[test]
fn what_is_received_is_recorded_while_the_crew_speaks_to_the_passengers() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut listener = following(&flier);
    let mut recorded = |flier: &mut Flier, is_in| {
        let key = RadioCommand::Key(AudioKey::Speaker, is_in);
        flier.send(Command::Radio(key));
        flier.fly(2.2);
        held(&orders(&mut listener, flier)).unwrap().talked_on
    };
    assert_eq!(recorded(&mut flier, true), Some(0));
    let mix = flier.suite.audio_mix();
    assert_eq!(mix.headsets[0].talks_on, None);
    assert_eq!(recorded(&mut flier, false), Some(0));
}

/// The display makes the tones: without power it makes none, and tells none later. The radios
/// are heard all the same.
#[test]
fn a_dark_display_is_silent() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.fly(1.0);
    assert!(flier.suite.afcs.is_engaged());
    let mut listener = following(&flier);
    assert!(flier.failures.switch("display-power", true));
    flier.fly(0.2);
    assert_eq!(
        flier.suite.afcs.disconnected().map(|how| how.by_itself),
        Some(true)
    );
    flier.suite.alerts.play(Sound::Traffic);
    let dark = orders(&mut listener, &flier);
    assert_eq!(played(&dark), []);
    let tones = held(&dark).unwrap();
    assert!(tones.disconnect.is_none() && tones.pull_up.is_none() && tones.stalling.is_none());
    assert!(tones.radios[0].voice > 0.0);
    assert!(flier.failures.switch("display-power", false));
    let mut later = Vec::new();
    for _ in 0..80 {
        flier.fly(0.5);
        later.extend(orders(&mut listener, &flier));
    }
    assert!(!played(&later).contains(&Sound::Traffic));
    // The autopilot that let go is told of as soon as there is something to tell it with.
    assert_eq!(held(&later).unwrap().disconnect, Some(LetGo::ByItself));
}
