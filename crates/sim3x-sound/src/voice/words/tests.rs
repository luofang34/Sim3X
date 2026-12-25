//! How the words of the airports' broadcasts are spelled.

use std::vec::Vec;

use super::{spelled, unknown};
use crate::bank::words;

#[test]
fn every_word_is_spelled_with_sounds_that_can_be_made() {
    for word in words() {
        let strange = unknown(spelled(word));
        assert_eq!(strange, Vec::<&str>::new(), "{word:?}");
    }
}
