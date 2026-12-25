//! What the sentences say.

use std::format;
use std::string::String;
use std::vec::Vec;

use sim3x_avionics::suite::alerts::{Away, Sound, WhereTo};

use super::{Piece, pieces, sentence};
use crate::tests::left;
use crate::{Bank, Mixer, Order, render};

const RATE_HZ: u32 = 8_000;

/// The sentence as it is written.
fn written(sound: Sound) -> String {
    let words = sentence(sound).unwrap().into_iter().flatten();
    let words: Vec<String> = words
        .map(|piece| match piece {
            Piece::Number(number) => format!(" {number}"),
            Piece::Comma => ",".into(),
            Piece::OClock => " o'clock".into(),
            word => format!(" {word:?}"),
        })
        .collect();
    words.concat().trim_start().into()
}

#[test]
fn it_says_the_hour_and_the_miles() {
    let at = |hour, nm| {
        let away = Away::of(nm);
        written(Sound::AirportAt(WhereTo { hour, away }))
    };
    // Whole miles and halves, and nothing counted below one or above thirty.
    for (nm, said) in [
        (0.0, "LessThan 1 Mile"),
        (0.9, "LessThan 1 Mile"),
        (1.0, "1 Mile"),
        (1.2, "1 Mile"),
        (1.3, "1 AndAHalf Miles"),
        (2.0, "2 Miles"),
        (7.2, "7 Miles"),
        (7.3, "7 AndAHalf Miles"),
        (7.8, "8 Miles"),
        (13.0, "13 Miles"),
        (20.5, "20 AndAHalf Miles"),
        (21.0, "20 1 Miles"),
        (24.4, "20 4 AndAHalf Miles"),
        (29.7, "20 9 AndAHalf Miles"),
        (30.2, "30 Miles"),
        (30.3, "MoreThan 30 Miles"),
        (58.0, "MoreThan 30 Miles"),
    ] {
        assert_eq!(at(3, nm), format!("Airport, 3 o'clock, {said}"), "{nm}");
    }
    let away = Away::HalfMiles(4);
    let land = Sound::Land(WhereTo { hour: 9, away });
    assert_eq!(
        written(land),
        "ManeuverAndLand, Airport, 9 o'clock, 2 Miles"
    );
    assert_eq!(sentence(Sound::Minimums), None);
}

#[test]
fn every_piece_of_every_sentence_is_kept_in_its_place() {
    for (place, piece) in pieces().enumerate() {
        assert_eq!(piece.place(), Some(place), "{piece:?}");
    }
    let kept = pieces().count();
    let away = (0..=u8::MAX)
        .map(Away::HalfMiles)
        .chain([Away::Nearer, Away::Farther]);
    for (hour, away) in (0..=13).flat_map(|hour| away.clone().map(move |away| (hour, away))) {
        let said = sentence(Sound::Land(WhereTo { hour, away })).unwrap();
        for piece in said.into_iter().flatten() {
            let known = piece.place().is_none_or(|place| place < kept);
            assert!(known && (piece.place().is_some() || piece == Piece::Comma));
            assert!(piece == Piece::Comma || pieces().any(|other| other == piece));
        }
    }
}

#[test]
fn it_is_heard_as_one_sentence() {
    let away = Away::HalfMiles(4);
    let sound = Sound::Land(WhereTo { hour: 11, away });
    let whole = render(sound, RATE_HZ);
    let seconds = whole.len() as f64 / f64::from(RATE_HZ);
    assert!((2.5..5.0).contains(&seconds), "{seconds}");
    let mut mixer = Mixer::new(Bank::full(RATE_HZ));
    mixer.obey(Order::Play(sound));
    for (at, sample) in whole.iter().enumerate() {
        assert!((left(&mut mixer) - sample).abs() < 1e-6, "{at}");
        assert_eq!(mixer.heard(), Some(sound), "{at}");
    }
    left(&mut mixer);
    assert_eq!(mixer.heard(), None);
    // The next one waits for its end.
    mixer.obey(Order::Play(sound));
    mixer.obey(Order::Play(Sound::TwoThousand));
    let mut after = 0;
    while mixer.heard() != Some(Sound::TwoThousand) {
        left(&mut mixer);
        after += 1;
    }
    assert!(after >= whole.len());
}
