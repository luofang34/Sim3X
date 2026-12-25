//! The tones: their pitches, and when they are keyed.

use std::vec::Vec;

use sim3x_avionics::suite::alerts::Sound;

use super::{amount, left, loudness};
use crate::{Bank, Held, LetGo, Marker, Mixer, Order, Radio, Stalling, Station, render};

const RATE_HZ: u32 = 48_000;

/// `seconds` of `held`, ordered again as often as a display does.
fn holding(held: Held, seconds: f64) -> Vec<f32> {
    let mut mixer = Mixer::new(Bank::empty(RATE_HZ));
    let samples = (seconds * f64::from(RATE_HZ)) as usize;
    (0..samples)
        .map(|index| {
            if index % 800 == 0 {
                mixer.obey(Order::Hold(held));
            }
            left(&mut mixer)
        })
        .collect()
}

/// When a tone starts, seconds.
fn beginnings(samples: &[f32]) -> Vec<f64> {
    let loud = loudness(samples, RATE_HZ, 5);
    let limit = 0.4 * loud.iter().copied().fold(0.0, f64::max);
    let starts = loud.windows(2).enumerate();
    let mut starts: Vec<f64> = starts
        .filter(|(_, pair)| pair[0] <= limit && pair[1] > limit)
        .map(|(index, _)| (index + 1) as f64 * 0.005)
        .collect();
    if loud[0] > limit {
        starts.insert(0, 0.0);
    }
    starts
}

/// The part of the time a tone is heard.
fn keyed(samples: &[f32]) -> f64 {
    let loud = loudness(samples, RATE_HZ, 5);
    let limit = 0.4 * loud.iter().copied().fold(0.0, f64::max);
    loud.iter().filter(|loud| **loud > limit).count() as f64 / loud.len() as f64
}

fn marker(marker: Marker) -> Held {
    Held {
        marker: Some(marker),
        ..Held::default()
    }
}

#[test]
fn an_outer_marker_is_two_dashes_a_second_of_400_hertz() {
    let samples = holding(marker(Marker::Outer), 4.0);
    assert!(amount(&samples, 400.0, RATE_HZ) > 10.0 * amount(&samples, 1_300.0, RATE_HZ));
    assert_eq!(beginnings(&samples).len(), 8);
    // A dash is three times as long as the gap after it.
    let part = keyed(&samples);
    assert!((0.7..0.8).contains(&part), "{part}");
}

#[test]
fn a_middle_marker_alternates_dots_and_dashes_of_1300_hertz() {
    let samples = holding(marker(Marker::Middle), 60.0 / 95.0 * 6.0);
    assert!(amount(&samples, 1_300.0, RATE_HZ) > 10.0 * amount(&samples, 400.0, RATE_HZ));
    let starts = beginnings(&samples);
    assert_eq!(starts.len(), 12, "{starts:?}");
    // A dot and its gap are half as long as a dash and its gap.
    for [dot, dash] in starts.as_chunks().0 {
        let gap = dash - dot;
        assert!((0.19..0.23).contains(&gap), "{gap}");
    }
}

#[test]
fn an_inner_marker_is_six_dots_a_second_of_3000_hertz() {
    let samples = holding(marker(Marker::Inner), 3.0);
    assert!(amount(&samples, 3_000.0, RATE_HZ) > 10.0 * amount(&samples, 1_300.0, RATE_HZ));
    assert_eq!(beginnings(&samples).len(), 18);
}

#[test]
fn an_unacknowledged_disconnect_goes_high_and_low_without_a_pause() {
    let held = Held {
        disconnect: Some(LetGo::ByItself),
        ..Held::default()
    };
    let samples = holding(held, 10.0);
    let loud = loudness(&samples, RATE_HZ, 20);
    let quietest = loud[1..].iter().copied().fold(1.0, f64::min);
    let loudest = loud.iter().copied().fold(0.0, f64::max);
    assert!(quietest > 0.7 * loudest, "{quietest} of {loudest}");
    let (halves, _) = samples.as_chunks::<{ RATE_HZ as usize / 4 }>();
    for (half, tone) in halves.iter().enumerate() {
        let (high, low) = (amount(tone, 1_150.0, RATE_HZ), amount(tone, 820.0, RATE_HZ));
        assert_eq!(high > low, half % 2 == 0, "half {half}: {high} {low}");
    }
}

#[test]
fn the_stall_tone_beeps_faster_with_the_angle_and_then_stays() {
    let rate = |part| {
        let held = Held {
            stalling: Some(Stalling::Near(part)),
            ..Held::default()
        };
        beginnings(&holding(held, 4.0)).len()
    };
    let rates = [0.0, 0.3, 0.6, 1.0].map(rate);
    assert!(rates.is_sorted_by(|a, b| a < b), "{rates:?}");
    let held = Held {
        stalling: Some(Stalling::Now),
        ..Held::default()
    };
    let samples = holding(held, 4.0);
    assert_eq!(beginnings(&samples).len(), 1);
    assert!(keyed(&samples) > 0.99);
}

fn stations(first: Option<Station>, second: Option<Station>) -> Held {
    Held {
        stations: [first, second],
        ..Held::default()
    }
}

/// How long each part of a tone lasts and how long the pause after it, in dots.
fn dots(samples: &[f32]) -> Vec<(u32, u32)> {
    let loud = loudness(samples, RATE_HZ, 5);
    let limit = 0.4 * loud.iter().copied().fold(0.0, f64::max);
    let mut runs: Vec<(bool, u32)> = Vec::new();
    for heard in loud.iter().map(|loud| *loud > limit) {
        match runs.last_mut() {
            Some((same, length)) if *same == heard => *length += 1,
            _ => runs.push((heard, 1)),
        }
    }
    let dots = |length: u32| libm::round(f64::from(length) * 0.005 / 0.12) as u32;
    runs.chunks(2)
        .map(|pair| {
            (
                dots(pair[0].1),
                pair.get(1).map_or(0, |pause| dots(pause.1)),
            )
        })
        .collect()
}

#[test]
fn a_station_sends_its_letters_every_ten_seconds() {
    let held = stations(Some(Station::new("ENO", 1.0)), None);
    let samples = holding(held, 20.0);
    assert!(amount(&samples, 1_020.0, RATE_HZ) > 10.0 * amount(&samples, 1_300.0, RATE_HZ));
    let sent = dots(&samples);
    // E is a dot, N a dash and a dot, O three dashes, and then nothing until ten seconds.
    let (first, second) = sent.split_at(6);
    assert_eq!(first[..5], [(1, 3), (3, 1), (1, 3), (3, 1), (3, 1)]);
    assert_eq!(first[5].0, 3);
    let whole: u32 = first.iter().map(|(part, pause)| part + pause).sum();
    assert!((82..=84).contains(&whole), "{whole} dots are ten seconds");
    assert_eq!(second[..5], first[..5]);
}

#[test]
fn a_station_is_as_loud_as_its_receiver_and_a_new_one_begins_at_once() {
    let loudest = |volume| {
        let held = stations(None, Some(Station::new("TTT", volume)));
        let samples = holding(held, 1.0);
        samples.iter().fold(0.0_f32, |most, s| most.max(s.abs()))
    };
    let part = loudest(0.5) / loudest(1.0);
    assert!((part - 0.5).abs() < 0.01, "{part}");
    let mut mixer = Mixer::new(Bank::empty(RATE_HZ));
    mixer.obey(Order::Hold(stations(Some(Station::new("E", 1.0)), None)));
    // The dot of the first is long over.
    let first: Vec<f32> = (0..RATE_HZ / 2).map(|_| left(&mut mixer)).collect();
    assert_eq!(first.last(), Some(&0.0));
    mixer.obey(Order::Hold(stations(Some(Station::new("T", 1.0)), None)));
    let next: Vec<f32> = (0..RATE_HZ / 2).map(|_| left(&mut mixer)).collect();
    assert_eq!(dots(&next)[0].0, 3);
}

/// The second radio with its squelch open and its volume at `noise`.
fn open_squelch(noise: f32) -> Held {
    let radio = Radio {
        noise,
        ..Radio::default()
    };
    Held {
        radios: [Radio::default(), radio],
        ..Held::default()
    }
}

#[test]
fn an_open_squelch_hisses_in_the_band_of_a_voice_as_loud_as_the_radio() {
    let noise = |volume| holding(open_squelch(volume), 1.0);
    let samples = noise(1.0);
    let around = |hz: f64| -> f64 {
        let near = (0..20).map(|n| amount(&samples, hz + 7.0 * f64::from(n), RATE_HZ));
        near.sum::<f64>() / 20.0
    };
    let [low, middle, high] = [40.0, 1_000.0, 14_000.0].map(around);
    assert!(
        middle > 2.0 * low && middle > 2.0 * high,
        "{low} {middle} {high}"
    );
    // A tone would stand out of the others by far.
    let loud = loudness(&samples, RATE_HZ, 1_000)[0];
    assert!(loud > 0.03 && middle < loud / 10.0, "{middle} in {loud}");
    let half = loudness(&noise(0.5), RATE_HZ, 1_000)[0];
    assert!((half / loud - 0.5).abs() < 0.01, "{half} of {loud}");
    let mut mixer = Mixer::new(Bank::empty(RATE_HZ));
    mixer.obey(Order::Hold(open_squelch(1.0)));
    for _ in 0..RATE_HZ / 10 {
        left(&mut mixer);
    }
    mixer.obey(Order::Hold(Held::default()));
    let after: Vec<f32> = (0..RATE_HZ / 10).map(|_| left(&mut mixer)).collect();
    assert_eq!(after.last(), Some(&0.0), "a closed squelch is silent");
}

#[test]
fn a_tone_stops_when_nobody_holds_it_any_more() {
    let mut mixer = Mixer::new(Bank::empty(RATE_HZ));
    mixer.obey(Order::Hold(marker(Marker::Outer)));
    let samples: Vec<f32> = (0..2 * RATE_HZ).map(|_| left(&mut mixer)).collect();
    let (heard, after) = samples.split_at(RATE_HZ as usize);
    assert!(heard[..RATE_HZ as usize / 4].iter().any(|s| s.abs() > 0.1));
    assert!(after.iter().all(|sample| *sample == 0.0));
}

#[test]
fn every_tone_begins_and_ends_in_silence_and_none_is_like_another() {
    let tones = [
        Sound::Altitude,
        Sound::Disconnect,
        Sound::YawDamper,
        Sound::Chime,
        Sound::Warning,
    ];
    let made = tones.map(|sound| render(sound, RATE_HZ));
    for (tone, sound) in made.iter().zip(tones) {
        assert!(tone.iter().all(|sample| sample.abs() <= 1.0));
        assert!(tone[0].abs() < 0.01, "{sound:?} begins with a click");
        assert!(
            tone[tone.len() - 1].abs() < 0.02,
            "{sound:?} ends with a click"
        );
        // A step from one sample to the next is a click too.
        let step = tone.windows(2).map(|s| (s[1] - s[0]).abs());
        assert!(step.fold(0.0, f32::max) < 0.25, "{sound:?} clicks");
    }
    for (index, tone) in made.iter().enumerate() {
        assert!(made[index + 1..].iter().all(|other| other != tone));
    }
}

#[test]
fn the_autopilot_let_go_by_hand_is_a_high_and_a_low_note_three_times_in_three_seconds() {
    let tone = render(Sound::Disconnect, RATE_HZ);
    let seconds = tone.len() as f64 / f64::from(RATE_HZ);
    assert!((seconds - 3.0).abs() < 0.05, "{seconds}");
    let begins: Vec<usize> = beginnings(&tone)
        .into_iter()
        .map(|at| (at * f64::from(RATE_HZ)) as usize)
        .collect();
    assert_eq!(begins.len(), 6, "{begins:?}");
    for (index, begin) in begins.into_iter().enumerate() {
        let note = &tone[begin..begin + RATE_HZ as usize / 8];
        let [high, low] = [1_150.0, 820.0].map(|hz| amount(note, hz, RATE_HZ));
        let is_high = high > 5.0 * low;
        assert!(is_high || low > 5.0 * high, "{high} and {low}");
        assert_eq!(is_high, index % 2 == 0, "note {index}");
    }
}
