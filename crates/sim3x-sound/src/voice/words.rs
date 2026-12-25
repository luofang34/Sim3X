//! The words of the airports' broadcasts, by their sounds as dictionaries of American English
//! write them, and how long each sound lasts where it stands.

#[cfg(test)]
mod tests;

use alloc::vec::Vec;

use sim3x_avionics::sensed::{Saying, Word};

use super::consonants::{
    B, CH, D, DH, DQ, DX, DZH, F, G, HH, HV, K, KK, L, LL, M, N, NG, P, R, S, SH, T, TH, TQ, TR,
    TT, V, W, Y, Z, ZH,
};
use super::phone::{Phone, Say, pause, say, sing};
use super::vowels::{AA, AE, AH, AO, AW, AX, AY, EH, ER, EY, IH, IY, OW, OY, UH, UW};

/// The sounds of `word`, those of its parts apart by a bar. The figure after a vowel says
/// how it is stressed: fully, half or not at all.
const fn spelled(word: Word) -> &'static str {
    match word {
        Word::Digit(digit) => match digit {
            0 => "Z IY1 R OW0",
            1 => "W AH1 N",
            2 => "T UW1",
            3 => "TH R IY1",
            4 => "F AO1 R",
            5 => "F AY1 V",
            6 => "S IH1 K S",
            7 => "S EH1 V AX0 N",
            8 => "EY1 T",
            _ => "N AY1 N ER0",
        },
        Word::Letter(letter) => name_of(letter),
        Word::Saying(saying) => said(saying),
        Word::Pause => "",
    }
}

const fn name_of(letter: char) -> &'static str {
    match letter {
        'A' => "AE1 L F AX0",
        'B' => "B R AA1 V OW0",
        'C' => "CH AA1 R L IY0",
        'D' => "D EH1 L T AX0",
        'E' => "EH1 K OW0",
        'F' => "F AA1 K S T R AA2 T",
        'G' => "G AA1 L F",
        'H' => "HH OW0 T EH1 L",
        'I' => "IH1 N D IY0 AX0",
        'J' => "JH UW1 L IY0 EH2 T",
        'K' => "K IY1 L OW0",
        'L' => "L IY1 M AX0",
        'M' => "M AY1 K",
        'N' => "N OW0 V EH1 M B ER0",
        'O' => "AO1 S K ER0",
        'P' => "P AX0 P AA1",
        'Q' => "K EH0 B EH1 K",
        'R' => "R OW1 M IY0 OW0",
        'S' => "S IY0 EH1 R AX0",
        'T' => "T AE1 NG G OW0",
        'U' => "Y UW1 N AX0 F AO2 R M",
        'V' => "V IH1 K T ER0",
        'W' => "W IH1 S K IY0",
        'X' => "EH1 K S R EY2",
        'Y' => "Y AE1 NG K IY0",
        _ => "Z UW1 L UW0",
    }
}

const fn said(saying: Saying) -> &'static str {
    match saying {
        Saying::Airport => "EH1 R P AO2 R T",
        Saying::Information => "IH2 N F ER0 M EY1 SH AX0 N",
        Saying::AutomatedObservation => {
            "AO1 T AX0 M EY2 T AX0 D | W EH1 DH ER0 | AA2 B Z ER0 V EY1 SH AX0 N"
        }
        Saying::Wind => "W IH1 N D",
        Saying::Variable => "V EH1 R IY0 AX0 B AX0 L",
        Saying::At => "AE1 T",
        Saying::Gusting => "G AH1 S T IH0 NG",
        Saying::Calm => "K AA1 M",
        Saying::Visibility => "V IH2 Z AX0 B IH1 L AX0 T IY0",
        Saying::LessThan => "L EH1 S | DH AE2 N",
        Saying::OneHalf => "W AH1 N | HH AE1 F",
        Saying::OneQuarter => "W AH1 N | K W AO1 R T ER0",
        Saying::ThreeQuarters => "TH R IY1 | K W AO1 R T ER0 Z",
        Saying::Rain => "R EY1 N",
        Saying::Snow => "S N OW1",
        Saying::Few => "F Y UW1 | K L AW1 D Z | AE1 T",
        Saying::Scattered => "S K AE1 T ER0 D | K L AW1 D Z | AE1 T",
        Saying::Ceiling => "S IY1 L IH0 NG",
        Saying::SkyClear => "S K AY1 | K L IH1 R",
        Saying::Hundred => "HH AH1 N D R AX0 D",
        Saying::Thousand => "TH AW1 Z AX0 N D",
        Saying::Temperature => "T EH1 M P R AX0 CH ER0",
        Saying::DewPoint => "D UW1 | P OY1 N T",
        Saying::Minus => "M AY1 N AX0 S",
        Saying::Altimeter => "AE0 L T IH1 M AX0 T ER0",
        Saying::RunwayInUse => {
            "L AE1 N D IH0 NG | AE0 N D | D AX0 P AA1 R T IH0 NG | R AH1 N W EY2"
        }
        Saying::Left => "L EH1 F T",
        Saying::Center => "S EH1 N T ER0",
        Saying::Right => "R AY1 T",
        Saying::AdviseYouHave => {
            "AE0 D V AY1 Z | AA0 N | IH0 N IH1 SH AX0 L | K AA1 N T AE2 K T | Y UW1 | HH AE1 V | IH2 N F ER0 M EY1 SH AX0 N"
        }
    }
}

/// What is said of `word`, sound by sound.
pub(crate) fn sounds(word: Word) -> Vec<Say> {
    pronounced(spelled(word))
}

/// What is said of words that are `spelled` like those of the broadcasts, sound by sound.
pub(super) fn pronounced(spelled: &str) -> Vec<Say> {
    let mut said = Vec::new();
    for part in spelled.split('|') {
        if !said.is_empty() {
            said.push(pause(45.0));
        }
        let names: Vec<&str> = part.split_whitespace().collect();
        for (at, name) in names.iter().enumerate() {
            let beside = |index: Option<usize>| index.and_then(|index| names.get(index)).copied();
            let place = Place {
                before: beside(at.checked_sub(1)),
                after: beside(Some(at + 1)),
            };
            match vowel(name) {
                Some(vowel) => said.push(vowel.said(at + 1 == names.len())),
                None => consonant(name, place, &mut said),
            }
        }
    }
    said
}

/// The names of the sounds beside one within a word.
#[derive(Debug, Clone, Copy)]
struct Place<'a> {
    before: Option<&'a str>,
    after: Option<&'a str>,
}

impl Place<'_> {
    /// Whether a vowel that is not stressed comes next.
    fn is_weak(self) -> bool {
        self.after.is_some_and(|name| name.ends_with('0'))
    }

    fn follows_a_vowel(self) -> bool {
        self.before.is_some_and(|name| vowel(name).is_some())
    }

    fn precedes_a_vowel(self) -> bool {
        self.after.is_some_and(|name| vowel(name).is_some())
    }
}

#[derive(Debug, Clone, Copy)]
struct Vowel {
    phone: Phone,
    ms: f64,
    /// Semitones above the voice's own pitch.
    pitch: f64,
}

impl Vowel {
    /// It in a word, longer at the word's end.
    fn said(self, last: bool) -> Say {
        let ms = if last { self.ms * 1.35 } else { self.ms };
        sing(self.phone, ms, self.pitch)
    }
}

fn vowel(name: &str) -> Option<Vowel> {
    let (phone, short) = match name.get(..2)? {
        "AA" => (AA, false),
        "AE" => (AE, false),
        "AH" => (AH, true),
        "AO" => (AO, false),
        "AW" => (AW, false),
        "AX" => (AX, true),
        "AY" => (AY, false),
        "EH" => (EH, true),
        "ER" => (ER, false),
        "EY" => (EY, false),
        "IH" => (IH, true),
        "IY" => (IY, false),
        "OW" => (OW, false),
        "OY" => (OY, false),
        "UH" => (UH, true),
        "UW" => (UW, false),
        _ => return None,
    };
    let (long_ms, short_ms, pitch) = match name.get(2..)? {
        "1" => (165.0, 115.0, 4.5),
        "2" => (135.0, 95.0, 2.0),
        _ => (100.0, 65.0, 0.0),
    };
    let ms = if short { short_ms } else { long_ms };
    Some(Vowel { phone, ms, pitch })
}

/// A consonant as it is said in its place; some are two sounds.
fn consonant(name: &str, place: Place<'_>, said: &mut Vec<Say>) {
    let after_s = place.before == Some("S");
    let last = place.after.is_none();
    let (phone, ms) = match name {
        "T" if place.after == Some("R") => (TR, 40.0),
        "T" if last => (TQ, 60.0),
        "T" if place.follows_a_vowel() && place.is_weak() => (DX, 28.0),
        "T" if after_s || place.is_weak() => (TT, 50.0),
        "T" => (T, 60.0),
        "K" if after_s || last || place.is_weak() => (KK, 65.0),
        "K" => (K, 60.0),
        "D" if last => (DQ, 55.0),
        "L" if !place.precedes_a_vowel() => (LL, 85.0),
        "HH" if place.follows_a_vowel() => (HV, 70.0),
        "JH" => {
            said.push(say(DZH, 35.0));
            (ZH, 65.0)
        }
        "CH" => {
            said.push(say(CH, 45.0));
            (SH, 75.0)
        }
        "B" => (B, 55.0),
        "D" => (D, 50.0),
        "DH" => (DH, 45.0),
        "F" => (F, 105.0),
        "G" => (G, 60.0),
        "HH" => (HH, 65.0),
        "L" => (L, 60.0),
        "M" => (M, 72.0),
        "N" => (N, 68.0),
        "NG" => (NG, 80.0),
        "P" => (P, 60.0),
        "R" => (R, 65.0),
        "S" => (S, 105.0),
        "SH" => (SH, 115.0),
        "TH" => (TH, 95.0),
        "V" => (V, 62.0),
        "W" => (W, 65.0),
        "Y" => (Y, 55.0),
        "Z" => (Z, 85.0),
        _ => return,
    };
    said.push(say(phone, ms));
}

/// The name of every sound in the words `spelled` that is not known here.
#[cfg(test)]
pub(super) fn unknown(spelled: &'static str) -> Vec<&'static str> {
    let place = Place {
        before: None,
        after: None,
    };
    let names = spelled.split_whitespace();
    let strange = |name: &&str| {
        let mut said = Vec::new();
        consonant(name, place, &mut said);
        *name != "|" && vowel(name).is_none() && said.is_empty()
    };
    names.filter(strange).collect()
}
