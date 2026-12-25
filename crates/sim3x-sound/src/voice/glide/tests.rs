//! How the words of the glide are spelled.

use sim3x_avionics::suite::alerts::Sound;

use super::super::words::unknown;
use super::{piece_spelled, spelled};
use crate::bank::ALL;
use crate::sentence::{Piece, pieces};

#[test]
fn every_word_is_spelled_with_sounds_that_can_be_made() {
    let of_sounds = ALL.into_iter().filter_map(spelled);
    for words in of_sounds.chain(pieces().map(piece_spelled)) {
        assert!(!words.is_empty());
        assert!(unknown(words).is_empty(), "{words}");
    }
    assert_eq!(piece_spelled(Piece::Comma), "");
    assert_eq!(spelled(Sound::Minimums), None);
}
