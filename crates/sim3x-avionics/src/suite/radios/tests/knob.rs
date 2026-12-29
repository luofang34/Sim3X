//! The knob of the panel and what is set with it.

use super::super::{AudioKnob, AudioLamp, AudioPanel, AudioSource, Cursor, Seat};
use super::*;
use crate::aircraft::AudioPanelKind;
use crate::sensed::failures::Failure;
use crate::suite::lamps::LampColour;

use AudioKey::{Auxiliary, Intercom, Marker, Music, Radio, Speaker, Squelch, Telephone};
use AudioKnob::{Inner, Outer, Press};

const PILOT: AudioKey = Intercom(Seat::Pilot);
const COPILOT: AudioKey = Intercom(Seat::Copilot);
const PASSENGERS: AudioKey = Intercom(Seat::Passengers);

/// The sources that a volume is set for here, as the cursor comes to them from the pilot's.
const STOPS: [AudioKey; 10] = [
    PILOT,
    COPILOT,
    PASSENGERS,
    Speaker,
    Marker,
    Telephone,
    Music(0),
    Music(1),
    Squelch,
    Auxiliary,
];

fn with_keys() -> Flier {
    let mut flier = level();
    flier.suite.aircraft.fitted.audio_panel = AudioPanelKind::OwnKeys;
    flier
}

fn turn(flier: &mut Flier, moved: AudioKnob) {
    assert_eq!(ask(flier, RadioCommand::Knob(moved)), Ok(()), "{moved:?}");
}

fn panel(flier: &Flier) -> &AudioPanel {
    &flier.suite.radios.audio
}

/// Where the cursor is for a volume.
fn at(flier: &Flier) -> Option<AudioKey> {
    match panel(flier).cursor {
        Cursor::Volume(at, _) => Some(at),
        _ => None,
    }
}

/// For whom it is chosen who hears it.
fn chosen(flier: &Flier) -> Option<AudioKey> {
    match panel(flier).cursor {
        Cursor::Distribution(at, _) => Some(at),
        _ => None,
    }
}

/// All volumes, in the order of the stops.
fn volumes(flier: &Flier) -> [f32; 10] {
    let panel = panel(flier);
    let [pilot, copilot, passengers] = panel.intercom_volume;
    let of = panel.volumes;
    let [first, second] = of.music;
    [
        pilot,
        copilot,
        passengers,
        of.speaker,
        of.marker,
        of.telephone,
        first,
        second,
        of.squelch,
        of.auxiliary,
    ]
}

/// The lamps that are lit at some time of a second, and those that are dark at some time of it.
fn seen(flier: &mut Flier) -> [Vec<AudioLamp>; 2] {
    let mut seen = [Vec::new(), Vec::new()];
    for _ in 0..20 {
        flier.fly(0.06);
        let lamps = flier.suite.audio_lamps();
        for lamp in super::super::AUDIO_LAMPS {
            let among = &mut seen[usize::from(lamps.brightness(lamp) == 0.0)];
            if !among.contains(&lamp) {
                among.push(lamp);
            }
        }
    }
    seen
}

/// The lamps that flash.
fn flashing(flier: &mut Flier) -> Vec<AudioLamp> {
    let [mut lit, dark] = seen(flier);
    lit.retain(|lamp| dark.contains(lamp));
    lit
}

/// The bars of the scale that are lit.
fn bars(flier: &Flier) -> Vec<AudioLamp> {
    let lamps = flier.suite.audio_lamps();
    let is_bar = |lamp: &AudioLamp| matches!(lamp, AudioLamp::Scale(_));
    lamps.lit().filter(is_bar).collect()
}

/// The lamps that are blue when they are lit.
fn blue(flier: &Flier) -> Vec<AudioLamp> {
    let lamps = flier.suite.audio_lamps();
    let of_panel = super::super::AUDIO_LAMPS.into_iter();
    let blue = of_panel.filter(|lamp| lamps.colour(*lamp) == LampColour::Blue);
    blue.collect()
}

/// 190-01134-12, "Intercom Volume and Squelch": the outer ring brings the cursor up, at the pilot's
/// key, and moves it.
#[test]
fn the_outer_ring_moves_the_cursor_over_what_has_no_volume_elsewhere() {
    let mut flier = with_keys();
    assert_eq!(at(&flier), None);
    let before = volumes(&flier);
    for stop in STOPS.into_iter().chain([PILOT, COPILOT]) {
        turn(&mut flier, Outer(1));
        assert_eq!(at(&flier), Some(stop));
    }
    for stop in [PILOT, Auxiliary, Squelch] {
        turn(&mut flier, Outer(-1));
        assert_eq!(at(&flier), Some(stop));
    }
    turn(&mut flier, Press);
    // Several clicks between two steps are as many as one by one.
    turn(&mut flier, Outer(4));
    assert_eq!(at(&flier), Some(Speaker));
    turn(&mut flier, Press);
    turn(&mut flier, Outer(-2));
    assert_eq!(at(&flier), Some(Auxiliary));
    assert_eq!(volumes(&flier), before);
}

/// The same section and those after it: each volume is set where the cursor is, and nothing else.
#[test]
fn the_inner_ring_sets_the_volume_that_the_cursor_is_at() {
    for (place, stop) in STOPS.into_iter().enumerate() {
        let mut flier = with_keys();
        let mut expected = volumes(&flier);
        turn(&mut flier, Outer(place as i16 + 1));
        assert_eq!(at(&flier), Some(stop));
        turn(&mut flier, Inner(-3));
        expected[place] -= 0.15;
        for (volume, expected) in volumes(&flier).into_iter().zip(expected) {
            assert!((volume - expected).abs() < 1e-6, "{stop:?}: {volume}");
        }
        turn(&mut flier, Inner(-100));
        assert_eq!(volumes(&flier)[place], 0.0, "{stop:?}");
        turn(&mut flier, Inner(1));
        assert_eq!(volumes(&flier)[place], 0.05, "{stop:?}");
        turn(&mut flier, Inner(i16::MAX));
        assert_eq!(volumes(&flier)[place], 1.0, "{stop:?}");
    }
}

/// The cursor goes back to the pilot's key, so that is what the inner ring is ready for.
#[test]
fn without_a_cursor_the_inner_ring_sets_the_volume_of_the_pilot() {
    let mut flier = with_keys();
    let before = volumes(&flier);
    turn(&mut flier, Inner(2));
    assert_eq!(at(&flier), Some(PILOT));
    assert!((volumes(&flier)[0] - before[0] - 0.1).abs() < 1e-6);
    assert_eq!(volumes(&flier)[1..], before[1..]);
}

/// "A few seconds" after the last hand, or at a press of the inner ring.
#[test]
fn the_cursor_ends_after_a_while_or_with_a_press() {
    let mut flier = with_keys();
    for moved in [Outer(3), Inner(1), Outer(1), Inner(-1)] {
        turn(&mut flier, moved);
        flier.fly(4.5);
        assert!(at(&flier).is_some(), "{moved:?}");
    }
    flier.fly(1.0);
    assert_eq!(at(&flier), None);
    turn(&mut flier, Outer(1));
    assert_eq!(at(&flier), Some(PILOT), "it begins there again");
    turn(&mut flier, Press);
    assert_eq!(panel(&flier).cursor, Cursor::Off);
    turn(&mut flier, Outer(2));
    flier.failures.fail(Failure::AudioPanelPower);
    flier.fly(0.1);
    assert_eq!(panel(&flier).cursor, Cursor::Off);
}

/// "Controls": the cursor is the lamp of a key, flashing, and there is but one above each. So it
/// flashes the same above a key that is selected and one that is not.
#[test]
fn the_lamp_flashes_where_the_cursor_is_whether_the_key_is_selected_or_not() {
    for is_selected in [false, true] {
        let mut flier = with_keys();
        if is_selected {
            press(&mut flier, Marker);
        }
        turn(&mut flier, Outer(5));
        assert_eq!(at(&flier), Some(Marker));
        assert_eq!(flashing(&mut flier), [AudioLamp::MarkerAudio]);
        assert_eq!(blue(&flier), []);
        turn(&mut flier, Press);
        assert_eq!(flashing(&mut flier), []);
        let [lit, _] = seen(&mut flier);
        assert_eq!(lit.contains(&AudioLamp::MarkerAudio), is_selected);
    }
}

/// "Controls", "Volume Indicator": so much of the scale as of the whole volume, for the one that the
/// cursor is at.
#[test]
fn the_scale_shows_the_volume_that_the_cursor_is_at() {
    let mut flier = with_keys();
    assert_eq!(bars(&flier), []);
    turn(&mut flier, Inner(-100));
    assert_eq!(bars(&flier), []);
    for (clicks, count) in [(1, 1), (1, 1), (1, 2), (7, 4), (1, 5), (8, 8), (1, 8)] {
        turn(&mut flier, Inner(clicks));
        let expected: Vec<_> = (0..count).map(AudioLamp::Scale).collect();
        assert_eq!(bars(&flier), expected);
    }
    turn(&mut flier, Press);
    assert_eq!(bars(&flier), []);
}

/// "Adjusting MKR, AUX, … Volume" and "Adjusting Speaker Volume".
#[test]
fn the_marker_and_the_speaker_are_as_loud_as_they_are_set() {
    let mut flier = with_keys();
    flier.suite.radios.audio.volumes.speaker = 0.5;
    flier.suite.radios.audio.volumes.marker = 0.4;
    press(&mut flier, Marker);
    press(&mut flier, Speaker);
    let mix = flier.suite.audio_mix();
    let heard = [
        AudioSource::Marker,
        AudioSource::Com(0),
        AudioSource::Alerts,
    ];
    let headset = heard.map(|source| mix.headsets[0].level(source));
    assert_eq!(headset, [0.4, 0.7, 0.8]);
    let speaker = heard.map(|source| mix.speaker_level(source));
    assert_eq!(speaker, [0.2, 0.35, 0.8], "the alerts are always heard");
}

/// "Features and Operation": the key changes between the squelch of the panel and that by hand,
/// which its lamp tells ("Volume/Squelch Control").
#[test]
fn the_squelch_is_set_by_hand_or_by_the_panel() {
    let mut flier = with_keys();
    for by_hand in [true, false] {
        press(&mut flier, Squelch);
        assert_eq!(panel(&flier).manual_squelch, by_hand);
        flier.fly(0.1);
        let lamps = flier.suite.audio_lamps();
        assert_eq!(lamps.brightness(AudioLamp::Squelch) > 0.0, by_hand);
    }
}

/// 190-01134-12, "Blue-Select Mode": the keys of the places choose who hears the telephone or the
/// music, and leave the intercom as it is.
#[test]
fn a_press_of_the_knob_has_the_keys_of_the_places_choose_who_hears_the_telephone() {
    let mut flier = with_keys();
    let on_intercom = panel(&flier).on_intercom;
    turn(&mut flier, Outer(1));
    turn(&mut flier, Press);
    assert_eq!(chosen(&flier), None, "the first press ends the cursor");
    turn(&mut flier, Press);
    assert_eq!(chosen(&flier), Some(Telephone));
    press(&mut flier, COPILOT);
    turn(&mut flier, Outer(1));
    assert_eq!(chosen(&flier), Some(Music(0)));
    press(&mut flier, PILOT);
    press(&mut flier, PASSENGERS);
    press(&mut flier, PASSENGERS);
    turn(&mut flier, Outer(1));
    assert_eq!(chosen(&flier), Some(Music(1)));
    press(&mut flier, PASSENGERS);
    let given = panel(&flier).distribution;
    assert_eq!(given.telephone, [true, false, true]);
    assert_eq!(given.music, [[false, true, true], [true, true, false]]);
    assert_eq!(panel(&flier).on_intercom, on_intercom);
    turn(&mut flier, Outer(1));
    assert_eq!(chosen(&flier), Some(Telephone));
    // Not even a long press does there what it does otherwise.
    hold(&mut flier, PASSENGERS, 3.0);
    assert!(!panel(&flier).radio_mutes_intercom);
    turn(&mut flier, Press);
    assert_eq!(panel(&flier).cursor, Cursor::Off);
}

/// The same section.
#[test]
fn another_key_or_ten_seconds_end_the_choice_of_who_hears_the_telephone() {
    let mut flier = with_keys();
    for stays in [Telephone, Music(0), Music(1), PILOT, PASSENGERS] {
        turn(&mut flier, Press);
        flier.fly(9.0);
        press(&mut flier, stays);
        flier.fly(9.0);
        assert_eq!(chosen(&flier), Some(Telephone), "{stays:?}");
        flier.fly(1.5);
        assert_eq!(panel(&flier).cursor, Cursor::Off, "{stays:?}");
    }
    let audio = panel(&flier);
    assert!(audio.telephone_heard && audio.music_heard == [true; 2]);
    let nav = Radio(TunerId::Nav(0));
    for ends in [nav, Speaker, Marker, Auxiliary, Squelch, AudioKey::Play] {
        turn(&mut flier, Press);
        press(&mut flier, ends);
        assert_eq!(panel(&flier).cursor, Cursor::Off, "{ends:?}");
    }
    let audio = panel(&flier);
    assert!(audio.nav_heard[0] && audio.speaker && audio.marker_heard);
}

/// "Controls" and "Intercom Volume and Squelch": the inner ring sets the volume of the source whose
/// lamp flashes, in white or in blue. "Blue-Select Mode" ends after ten seconds with no input, and a
/// turn of that ring is one.
#[test]
fn the_inner_ring_sets_the_volume_of_that_of_which_it_is_chosen_who_hears_it() {
    for (clicks, stop) in [Telephone, Music(0), Music(1)].into_iter().enumerate() {
        let mut flier = with_keys();
        let given = panel(&flier).distribution;
        turn(&mut flier, Press);
        turn(&mut flier, Outer(clicks as i16));
        let place = STOPS.iter().position(|it| *it == stop).unwrap();
        let mut expected = volumes(&flier);
        flier.fly(9.0);
        turn(&mut flier, Inner(-100));
        expected[place] = 0.0;
        assert_eq!(volumes(&flier), expected, "{stop:?}");
        assert_eq!(bars(&flier), [], "{stop:?}");
        turn(&mut flier, Inner(10));
        expected[place] = 0.5;
        assert_eq!(volumes(&flier), expected, "{stop:?}");
        assert_eq!(bars(&flier).len(), 4, "{stop:?}");
        flier.fly(9.0);
        assert_eq!(chosen(&flier), Some(stop));
        assert_eq!(panel(&flier).distribution, given);
        flier.fly(1.5);
        assert_eq!(chosen(&flier), None, "{stop:?}");
        assert_eq!(bars(&flier), [], "{stop:?}");
    }
}

/// The same section, and its figure: blue above whoever hears it, and flashing blue above what it is.
#[test]
fn blue_lamps_tell_who_hears_the_telephone() {
    use AudioLamp::{Intercom as Place, Microphone, Telephone as Phone};
    let mut flier = with_keys();
    assert_eq!(blue(&flier), []);
    turn(&mut flier, Press);
    press(&mut flier, PILOT);
    let places = [Seat::Pilot, Seat::Copilot, Seat::Passengers].map(Place);
    assert_eq!(blue(&flier), [places[0], places[1], places[2], Phone]);
    assert_eq!(flashing(&mut flier), [Phone]);
    let [lit, _] = seen(&mut flier);
    let com = AudioLamp::Radio(TunerId::Com(0));
    let scale = bars(&flier);
    assert_eq!((scale.len(), lit.len()), (6, 5 + 6), "{lit:?}");
    for lamp in [Microphone(0), com, places[1], places[2], Phone] {
        assert!(lit.contains(&lamp), "{lamp:?}");
    }
    turn(&mut flier, Press);
    assert_eq!(blue(&flier), []);
}

/// "Copilot Configured as Crew or Passenger": they are given what the passengers are, and their key
/// has no use.
#[test]
fn a_copilot_who_is_a_passenger_is_given_what_the_passengers_are() {
    let mut flier = with_keys();
    hold(&mut flier, COPILOT, 2.2);
    turn(&mut flier, Press);
    let before = panel(&flier).distribution;
    press(&mut flier, COPILOT);
    assert_eq!(panel(&flier).distribution, before);
    assert_eq!(chosen(&flier), Some(Telephone));
    let [lit, _] = seen(&mut flier);
    assert!(!lit.contains(&AudioLamp::Intercom(Seat::Copilot)));
}
