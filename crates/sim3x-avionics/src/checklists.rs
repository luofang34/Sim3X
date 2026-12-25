//! Checklists, and the file on the memory card that brings them.
//!
//! The file has the form that the checklist editor of the original displays writes, so a crew
//! can use the lists it has. It is begun by six bytes that name the form and by which list is
//! to be open first. Lines of text follow, each ended by a carriage return and a line feed:
//!
//! - five lines that describe the file;
//! - `<0` and a name, which begins a group, and `>`, which ends it;
//! - in a group `(0` and a name, which begins a list, and `)`, which ends it;
//! - in a list its lines, each begun by a letter for its kind and by its place, a figure from
//!   `0` to `4` or `c` for the middle. In an item with a response the first `~` parts the two;
//! - `END`.
//!
//! The last four bytes are a checksum of all that is before them. A file that does not bear it
//! out, or has a line that is none of these, is refused as a whole: a list that lacks an item
//! without saying so is worse than none.

mod form;
mod reader;
#[cfg(test)]
mod tests;
mod writer;

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

pub use reader::read;
pub use writer::write;

/// The longest file, bytes: some times what a crew has lists for. The avionics are told anew
/// to every display many times a second, and the lists with them.
pub const LONGEST: usize = 256 << 10;
/// The longest line, bytes.
pub const LONGEST_LINE: usize = 1_000;
/// The most groups in a file and the most lists in a group, as far as the file can count.
pub const MOST_LISTS: usize = 255;
/// The most lines in a list.
pub const MOST_LINES: usize = 500;

/// Where a line begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placing {
    /// So many steps in, from none to four.
    In(u8),
    /// In the middle.
    Centred,
}

/// What a line that is no item is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    /// The heading of the lines beneath it.
    Heading,
    /// A warning.
    Warning,
    /// A caution.
    Caution,
    /// A note.
    Note,
    /// Anything else.
    Plain,
}

/// A line of a checklist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckItem {
    /// Something to check.
    Check {
        /// Where it begins.
        placing: Placing,
        /// What to check.
        challenge: String,
        /// What it should be, if the list says.
        response: Option<String>,
    },
    /// Something to read.
    Words {
        /// Where it begins.
        placing: Placing,
        /// What it is for.
        tone: Tone,
        /// What there is to read.
        words: String,
    },
    /// An empty line.
    Blank,
}

/// A checklist.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Checklist {
    /// Its name.
    pub title: String,
    /// Its lines.
    pub items: Vec<CheckItem>,
}

/// Checklists that belong together.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ListGroup {
    /// The name of the group.
    pub name: String,
    /// Its lists.
    pub lists: Vec<Checklist>,
}

/// Which list is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ListAt {
    /// The place of its group among the groups.
    pub group: usize,
    /// Its place in the group.
    pub list: usize,
}

/// What a file of checklists holds.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Checklists {
    /// What the file is called.
    pub name: String,
    /// The make and the model of the aircraft.
    pub model: String,
    /// Which aircraft it is for.
    pub aircraft: String,
    /// Who made the aircraft.
    pub manufacturer: String,
    /// Whose work the lists are.
    pub copyright: String,
    /// The list that is open first.
    pub first: ListAt,
    /// The lists.
    pub groups: Vec<ListGroup>,
}

impl Checklists {
    /// The list `at` a place.
    #[must_use]
    pub fn list(&self, at: ListAt) -> Option<&Checklist> {
        self.groups.get(at.group)?.lists.get(at.list)
    }
}

/// Why there are no checklists, though there is a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChecklistFault {
    /// The file is something else.
    OtherForm,
    /// The checksum is not that of the file.
    Damaged,
    /// There is more than the unit takes.
    TooLarge,
    /// A line is none that there can be. The first of the file, with the sign of the form,
    /// is 1.
    Line(u32),
    /// There is more than one file.
    Several,
    /// The card does not give the file.
    Unreadable,
}

impl ChecklistFault {
    /// What the crew is told.
    #[must_use]
    pub fn message(self) -> String {
        match self {
            Self::OtherForm => "Checklist file is of another form".to_owned(),
            Self::Damaged => "Checklist file is damaged".to_owned(),
            Self::TooLarge => "Checklist file is too large".to_owned(),
            Self::Line(line) => format!("Checklist file has a fault in line {line}"),
            Self::Several => "More than one checklist file on the card".to_owned(),
            Self::Unreadable => "Checklist file cannot be read".to_owned(),
        }
    }
}

/// FNV-1a. The checksum of the form is no mark: over a file that ends with it, it is always
/// the same.
fn mark(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |mark, byte| {
        (mark ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What the avionics are told of the file on the card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardLists {
    /// A number that tells the file from another.
    mark: u64,
    /// Why it is not used.
    fault: Option<ChecklistFault>,
    lists: Checklists,
}

impl CardLists {
    /// The file that has these `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        let read = read(bytes);
        Self {
            mark: mark(bytes),
            fault: read.as_ref().err().copied(),
            lists: read.unwrap_or_default(),
        }
    }

    /// The file that a card with nothing else on it has for an aircraft with these `lists`;
    /// none if there are no lists.
    #[must_use]
    pub fn on_new_card(lists: &Checklists) -> Option<Self> {
        let written = (!lists.groups.is_empty()).then(|| write(lists))?;
        Some(written.map_or_else(Self::refused, |bytes| Self::of(&bytes)))
    }

    /// A file that is there and cannot be used.
    #[must_use]
    pub fn refused(fault: ChecklistFault) -> Self {
        Self {
            mark: 0,
            fault: Some(fault),
            lists: Checklists::default(),
        }
    }

    /// Whether both are the same file.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        (self.mark, self.fault) == (other.mark, other.fault)
    }

    /// Why the file is not used.
    #[must_use]
    pub const fn fault(&self) -> Option<ChecklistFault> {
        self.fault
    }

    /// Its lists; none if it cannot be used.
    #[must_use]
    pub const fn lists(&self) -> &Checklists {
        &self.lists
    }
}
