//! What stands on the units' screens, read back out of the pictures.

mod album;
mod ink;
mod navigator;
mod second_radio;
mod standby;
mod transponder;

use sim_glass::{Faces, UnitFrame};

use crate::UnitFaces;

/// The painter of the tests.
fn faces() -> UnitFaces {
    UnitFaces::new(Faces::load().unwrap())
}

/// The names of what `frame` letters, sorted.
fn words(frame: &UnitFrame) -> Vec<String> {
    let mut words: Vec<String> = ink::Ink::of(frame)
        .words
        .into_iter()
        .map(|word| word.text)
        .collect();
    words.sort();
    words
}
