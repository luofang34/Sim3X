//! One picture of each thing a unit can show, to compare with its guide.
//!
//! `SIM3X_FRAMES` names the folder the frames go to, as for the album of the display.

use std::path::PathBuf;

use sim_glass::UnitFrame;

use super::ink::{Ink, lies_in, meet};
use super::{faces, second_radio, transponder};
use crate::faces::whole;

/// Every frame with its name.
fn shots() -> Vec<(&'static str, UnitFrame)> {
    let mut faces = faces();
    let mut shots = second_radio::shots(&mut faces);
    shots.extend(transponder::shots(&mut faces));
    shots
}

/// A word that is cut off at the edge, or that lies over another one, cannot be read.
#[test]
fn every_word_has_room_of_its_own_on_the_screen() {
    for (name, frame) in shots() {
        let ink = Ink::of(&frame);
        assert!(!ink.words.is_empty(), "{name} letters something");
        for (nth, word) in ink.words.iter().enumerate() {
            assert!(lies_in(word.over, whole(frame.size)), "{name}: {word:?}");
            let others = ink.words.iter().skip(nth + 1);
            // The window over the page hides what lies beneath it.
            let is_free = |other: &&super::ink::Word| !meet(word.over, other.over);
            let hides = name.ends_with("off");
            assert!(
                hides || others.clone().all(|other| is_free(&other)),
                "{name}: {word:?}"
            );
        }
    }
}

#[test]
#[ignore = "writes frames for pictures to look at"]
fn write_frames() {
    let folder = PathBuf::from(std::env::var_os("SIM3X_FRAMES").unwrap());
    for (name, frame) in shots() {
        let frame = postcard::to_stdvec(&frame).unwrap();
        std::fs::write(folder.join(format!("{name}.frame")), frame).unwrap();
    }
}
