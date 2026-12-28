//! One picture of each thing a unit can show, to compare with its guide.
//!
//! `SIM3X_FRAMES` names the folder the frames go to, as for the album of the display.

use std::path::PathBuf;

use sim_glass::UnitFrame;

use super::ink::{Ink, lies_in, meet};
use super::{faces, navigator, second_radio, transponder};
use crate::faces::whole;

/// Every frame with its name.
fn shots() -> Vec<(String, UnitFrame)> {
    let mut faces = faces();
    let others = second_radio::shots(&mut faces).into_iter();
    let others = others.chain(transponder::shots(&mut faces));
    let mut shots: Vec<_> = others
        .map(|(name, frame)| (name.to_owned(), frame))
        .collect();
    shots.extend(navigator::shots(&mut faces));
    shots
}

/// A word that is cut off at the edge, or that lies over another one, cannot be read.
#[test]
fn every_word_has_room_of_its_own_on_the_screen() {
    let mut faults = Vec::new();
    for (name, frame) in shots() {
        let ink = Ink::of(&frame);
        assert!(!ink.words.is_empty(), "{name} letters something");
        // The window over the page hides what lies beneath it.
        let hides = name.ends_with("off");
        for (nth, word) in ink.words.iter().enumerate() {
            if !lies_in(word.over, whole(frame.size)) {
                faults.push(format!("{name}: {word:?} is cut off"));
            }
            let mut others = ink.words.iter().skip(nth + 1);
            if let Some(other) = others.find(|other| !hides && meet(word.over, other.over)) {
                faults.push(format!("{name}: {word:?} and {other:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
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
