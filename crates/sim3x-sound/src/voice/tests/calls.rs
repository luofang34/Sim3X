//! That each call has the words the guides give it. A word is known by its consonants, as a
//! dictionary has them: no two words of the calls share theirs in their order.

use std::format;
use std::string::String;
use std::vec::Vec;

use sim3x_avionics::suite::alerts::Sound;

use super::super::consonants::{
    B, CH, D, DH, DQ, DX, DZH, F, G, HH, HV, K, KK, L, LL, M, N, NG, P, R, S, SH, T, TH, TQ, TR,
    TRH, TT, V, W, Y, Z, ZH,
};
use super::super::phone::Phone;
use super::super::said;
use super::super::vowels::ER;
use super::{Say, phrases};

/// The words of the calls and what a mouth does for each, by hand from a dictionary. The R of
/// "vertical", of "failure" and of "emergency" is part of a vowel.
const WORDS: [(&str, &str); 43] = [
    ("active", "K T V"),
    ("altitude", "L T T D"),
    ("disabled", "D S B L D"),
    ("low", "L"),
    ("ahead", "H D"),
    ("airport", "R P R T"),
    ("airports", "R P R T S"),
    ("airspeed", "R S P D"),
    ("alternate", "L T R N T"),
    ("approaching", "P R CH NG"),
    ("area", "R"),
    ("autopilot", "T P L T"),
    ("available", "V L B L"),
    ("canceled", "K N S L D"),
    ("caution", "K SH N"),
    ("consider", "K N S D R"),
    ("disconnect", "D S K N K T"),
    ("emergency", "M R J N S"),
    ("engaging", "N G J NG"),
    ("failure", "F L Y R"),
    ("five", "F V"),
    ("glide", "G L D"),
    ("hundred", "H N D R D"),
    ("landing", "L N D NG"),
    ("minimums", "M N M M Z"),
    ("no", "N"),
    ("not", "N T"),
    ("obstacle", "B S T K L"),
    ("of", "V"),
    ("one", "W N"),
    ("out", "T"),
    ("pull", "P L"),
    ("range", "R N J"),
    ("rate", "R T"),
    ("sink", "S NG K"),
    ("terrain", "T R N"),
    ("thousand", "TH Z N D"),
    ("track", "T R K"),
    ("traffic", "T R F K"),
    ("two", "T"),
    ("up", "P"),
    ("vertical", "V R T K L"),
    ("within", "W TH N"),
];

/// The calls, as the guide of the display has them. The words of the end of an emergency
/// glide are the navigator's, and "airspeed" is said twice after the autopilot's own guide.
const CALLS: [(Sound, &str); 29] = [
    (Sound::Minimums, "minimums minimums"),
    (Sound::EngagingAutopilot, "engaging autopilot"),
    (Sound::FiveHundred, "five hundred"),
    (Sound::VerticalTrack, "vertical track"),
    (Sound::Traffic, "traffic"),
    (Sound::TrafficLost, "traffic not available"),
    (Sound::CautionTerrain, "caution terrain"),
    (Sound::CautionTerrainAhead, "caution terrain ahead"),
    (Sound::TerrainPullUp, "terrain ahead pull up"),
    (Sound::TerrainTwicePullUp, "terrain terrain pull up pull up"),
    (Sound::CautionObstacle, "caution obstacle"),
    (Sound::CautionObstacleAhead, "caution obstacle ahead"),
    (Sound::ObstaclePullUp, "obstacle ahead pull up"),
    (
        Sound::ObstacleTwicePullUp,
        "obstacle obstacle pull up pull up",
    ),
    (Sound::CautionSinkRate, "caution sink rate"),
    (Sound::SinkRatePullUp, "sink rate pull up"),
    (Sound::PullUp, "pull up"),
    (Sound::Airspeed, "airspeed airspeed"),
    (Sound::AirportOutOfRange, "airport out of range"),
    (Sound::NoAirports, "no airports within glide range"),
    (Sound::DisconnectAutopilot, "disconnect autopilot"),
    (Sound::ApproachingAirport, "approaching airport"),
    (Sound::GlideActive, "emergency glide active"),
    (Sound::GlideDisabled, "emergency glide disabled"),
    (Sound::GlideTooLow, "emergency glide disabled low altitude"),
    (Sound::GlideCancelled, "emergency glide canceled"),
    (
        Sound::GlideFailed,
        "emergency glide failure consider alternate landing area",
    ),
    (Sound::TwoThousand, "two thousand"),
    (Sound::OneThousand, "one thousand"),
];

/// The letters of a sound, one for all the ways it is made; none for a vowel.
fn letters(phone: Phone) -> Option<&'static str> {
    let known: [(&[Phone], &str); 23] = [
        (&[B], "B"),
        (&[CH], "CH"),
        (&[D, DQ], "D"),
        (&[DH, TH], "TH"),
        (&[DZH], "J"),
        (&[ZH], "ZH"),
        (&[F], "F"),
        (&[G], "G"),
        (&[HH, HV], "H"),
        (&[K, KK], "K"),
        (&[L, LL], "L"),
        (&[M], "M"),
        (&[N], "N"),
        (&[NG], "NG"),
        (&[P], "P"),
        (&[R, ER], "R"),
        (&[S], "S"),
        (&[SH], "SH"),
        (&[T, TT, TQ, TR, TRH, DX], "T"),
        (&[V], "V"),
        (&[W], "W"),
        (&[Y], "Y"),
        (&[Z], "Z"),
    ];
    let found = known.iter().find(|(phones, _)| phones.contains(&phone));
    found.map(|(_, letters)| *letters)
}

/// What is heard of the consonants of `sound`. A sound held on or let go is one.
fn heard(says: &[Say]) -> String {
    let mut told: Vec<&str> = Vec::new();
    for say in says {
        let Some(letter) = letters(say.phone) else {
            told.push("-");
            continue;
        };
        // The J of "range" and the CH of "approaching" are stops that open into their hiss.
        let hiss = [("J", "ZH"), ("CH", "SH")];
        if hiss.contains(&(told.last().copied().unwrap_or_default(), letter)) {
            continue;
        }
        if told.last() != Some(&letter) {
            told.push(letter);
        }
    }
    told.retain(|letter| *letter != "-");
    told.join(" ")
}

fn consonants(words: &str) -> String {
    let of = |word: &str| {
        let known = WORDS.iter().find(|(known, _)| *known == word);
        known.unwrap_or_else(|| panic!("{word}")).1
    };
    words.split(' ').map(of).collect::<Vec<_>>().join(" ")
}

#[test]
fn every_call_has_the_words_the_guides_give_it() {
    for (sound, _) in phrases() {
        assert!(CALLS.iter().any(|(call, _)| *call == sound), "{sound:?}");
    }
    let wrong: Vec<String> = CALLS
        .iter()
        .filter_map(|(sound, words)| {
            let (heard, wanted) = (heard(&said(*sound)), consonants(words));
            (heard != wanted).then(|| format!("{sound:?}: {heard}, and {words} is {wanted}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
