//! What is said in a glide without the engine, as dictionaries of American English write it.

#[cfg(test)]
mod tests;

use alloc::vec::Vec;

use sim3x_avionics::suite::alerts::Sound;

use super::phone::Say;
use super::words::pronounced;
use crate::sentence::Piece;

/// How `sound` is spelled; none of one that is said otherwise. The N of "range" is long, or it
/// is taken for "rage".
const fn spelled(sound: Sound) -> Option<&'static str> {
    Some(match sound {
        Sound::ApproachingAirport => "AX0 P R OW1 CH IH0 NG | EH1 R P AO2 R T",
        Sound::DisconnectAutopilot => "D IH2 S K AX0 N EH1 K T | AO1 T OW0 P AY2 L AX0 T",
        Sound::AirportOutOfRange => "EH1 R P AO2 R T | AW1 T | AX0 V | R EY1 N N N JH",
        Sound::NoAirports => {
            "N OW1 | EH1 R P AO2 R T S | W IH0 DH IH1 N | G L AY1 D | R EY1 N N N JH"
        }
        Sound::GlideActive => "IH0 M ER1 JH AX0 N S IY0 | G L AY1 D | AE1 K T IH0 V",
        Sound::GlideDisabled => "IH0 M ER1 JH AX0 N S IY0 | G L AY1 D | D IH0 S EY1 B AX0 L D",
        Sound::GlideTooLow => {
            "IH0 M ER1 JH AX0 N S IY0 | G L AY1 D | D IH0 S EY1 B AX0 L D | L OW1 | AE1 L T IH0 T UW2 D"
        }
        Sound::GlideCancelled => "IH0 M ER1 JH AX0 N S IY0 | G L AY1 D | K AE1 N S AX0 L D",
        // Several bars are the stop between two sentences.
        Sound::GlideFailed => {
            "IH0 M ER1 JH AX0 N S IY0 | G L AY1 D | F EY1 L Y ER0 | | | | \
             K AX0 N S IH1 D ER0 | AO1 L T ER0 N AX0 T | L AE1 N D IH0 NG | EH1 R IY0 AX0"
        }
        Sound::TwoThousand => "T UW1 | TH AW1 Z AX0 N D",
        Sound::OneThousand => "W AH1 N | TH AW1 Z AX0 N D",
        _ => return None,
    })
}

/// What is said of `sound`, if it is one of the glide.
pub(super) fn said(sound: Sound) -> Option<Vec<Say>> {
    spelled(sound).map(pronounced)
}

/// What is said of `piece`.
pub(super) fn piece(piece: Piece) -> Vec<Say> {
    pronounced(piece_spelled(piece))
}

const fn piece_spelled(piece: Piece) -> &'static str {
    match piece {
        Piece::ManeuverAndLand => "M AX0 N UW1 V ER0 | AE0 N D | L AE1 N D",
        Piece::Airport => "EH1 R P AO2 R T",
        Piece::OClock => "AX0 K L AA1 K",
        Piece::Mile => "M AY1 L",
        Piece::Miles => "M AY1 L Z",
        Piece::AndAHalf => "AE0 N D | AX0 | HH AE1 F",
        Piece::MoreThan => "M AO1 R | DH AE0 N",
        Piece::LessThan => "L EH1 S | DH AE0 N",
        Piece::Comma => "",
        Piece::Number(number) => number_name(number),
    }
}

const fn number_name(number: u8) -> &'static str {
    match number {
        1 => "W AH1 N",
        2 => "T UW1",
        3 => "TH R IY1",
        4 => "F AO1 R",
        5 => "F AY1 V",
        6 => "S IH1 K S",
        7 => "S EH1 V AX0 N",
        8 => "EY1 T",
        9 => "N AY1 N",
        10 => "T EH1 N",
        11 => "IH0 L EH1 V AX0 N",
        12 => "T W EH1 L V",
        13 => "TH ER1 T IY2 N",
        14 => "F AO1 R T IY2 N",
        15 => "F IH1 F T IY2 N",
        16 => "S IH1 K S T IY2 N",
        17 => "S EH1 V AX0 N T IY2 N",
        18 => "EY1 T IY2 N",
        19 => "N AY1 N T IY2 N",
        20 => "T W EH1 N T IY0",
        30 => "TH ER1 T IY0",
        _ => "",
    }
}
