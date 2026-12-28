//! The memory of several units in one file.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::MemoryFile;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Radio {
    khz: u32,
    volume: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
struct Shelf {
    upper: Option<Radio>,
    lower: Option<Radio>,
}

const UPPER: Radio = Radio {
    khz: 118_100,
    volume: 0.35,
};
const LOWER: Radio = Radio {
    khz: 121_500,
    volume: 1.0,
};
const BOTH: Shelf = Shelf {
    upper: Some(UPPER),
    lower: Some(LOWER),
};

fn file(folder: &Path) -> MemoryFile<Shelf> {
    MemoryFile::in_folder(folder, "shelf")
}

fn stands(folder: &Path) -> Option<Shelf> {
    let text = std::fs::read(folder.join("shelf.json")).ok()?;
    serde_json::from_slice(&text).ok()
}

#[test]
fn an_entry_that_is_damaged_is_lost_whole_and_alone() {
    let damaged = [
        json!(7),
        json!({ "khz": 118_100 }),
        json!({ "khz": "118.1", "volume": 0.35 }),
    ];
    for entry in damaged {
        let folder = tempfile::tempdir().unwrap();
        let mut text = serde_json::to_value(BOTH).unwrap();
        text["upper"] = entry.clone();
        let text = text.to_string();
        std::fs::write(folder.path().join("shelf.json"), &text).unwrap();
        let mut memory = file(folder.path());
        let left = Shelf {
            upper: None,
            ..BOTH
        };
        assert_eq!(memory.read_blocking(), Some(left), "{entry}");
        let aside = folder.path().join("shelf.unusable.json");
        assert_eq!(std::fs::read_to_string(aside).unwrap(), text);
        assert_eq!(stands(folder.path()), None);
        // What is left is written though nothing of it has changed.
        memory.keep_blocking(left);
        assert_eq!(stands(folder.path()), Some(left));
        assert_eq!(file(folder.path()).read_blocking(), Some(left));
    }
}

#[test]
fn a_file_that_is_no_memory_leaves_nothing_known() {
    for text in ["", "null", "[1, 2]", "\0"] {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("shelf.json"), text).unwrap();
        let read = file(folder.path()).read_blocking();
        assert_eq!(read, Some(Shelf::default()), "{text}");
        assert_eq!(stands(folder.path()), None);
    }
    let new = tempfile::tempdir().unwrap();
    assert_eq!(file(new.path()).read_blocking(), None);
}

#[test]
fn it_is_written_now_and_then_and_only_when_it_has_changed() {
    let folder = tempfile::tempdir().unwrap();
    let mut memory = file(folder.path());
    memory.step_blocking(|| BOTH);
    assert_eq!(stands(folder.path()), Some(BOTH), "at once");
    let next = Shelf::default();
    memory.step_blocking(|| next);
    assert_eq!(stands(folder.path()), Some(BOTH), "it is too early");
    memory.keep_blocking(next);
    assert_eq!(stands(folder.path()), Some(next));
    std::fs::remove_file(folder.path().join("shelf.json")).unwrap();
    memory.keep_blocking(next);
    assert_eq!(stands(folder.path()), None, "it was written before");
}
