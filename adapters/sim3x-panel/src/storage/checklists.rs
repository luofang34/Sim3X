//! The file of checklists in the root of the card.

#[cfg(test)]
mod tests;

use std::fs::{File, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sim3x_avionics::Suite;
use sim3x_avionics::checklists::{CardLists, ChecklistFault, Checklists, LONGEST, write};
use sim3x_avionics::command::{CheckCommand, Command};
use web_time::Instant;

use super::{StorageError, at, regret};

/// What its name ends with, and what that of an aircraft's own lists is.
const ENDING: &str = "ace";
const NAME: &str = "chklist.ace";
/// How often it is looked for, for a person may put one there or change it.
const LOOKED_FOR: Duration = Duration::from_secs(2);

/// The file, and what was in it.
#[derive(Debug)]
pub(super) struct ChecklistFile {
    card: PathBuf,
    /// The card has just been made, and has no file yet.
    new: bool,
    looked: Option<Instant>,
    /// The file that was read last, its size and its time.
    known: Option<Found>,
    lists: Option<CardLists>,
}

type Found = (PathBuf, u64, Option<SystemTime>);

impl ChecklistFile {
    pub(super) const fn on(card: PathBuf, new: bool) -> Self {
        Self {
            card,
            new,
            looked: None,
            known: None,
            lists: None,
        }
    }

    /// Lets the next step look for the file again.
    #[cfg(test)]
    pub(super) const fn looked_again(&mut self) {
        self.looked = None;
    }

    /// Tells the avionics what is in the file when that is not what they know. A new card is
    /// given the lists of the aircraft first; one that was there before is the crew's.
    pub(super) fn step_blocking(&mut self, suite: &Suite) -> Option<Command> {
        if std::mem::take(&mut self.new)
            && let Err(error) = self.write_blocking(&suite.aircraft.checklists)
        {
            regret(&error, "a new card has no checklists");
        }
        let since = self.looked.map(|looked| looked.elapsed());
        if since.is_none_or(|since| since >= LOOKED_FOR) {
            self.looked = Some(Instant::now());
            self.look_blocking();
        }
        let lists = self.lists.as_ref();
        let told = || CheckCommand::Card(lists.cloned().map(Box::new));
        (!suite.checks.knows(lists)).then(|| Command::Check(told()))
    }

    fn look_blocking(&mut self) {
        let mut files = files_blocking(&self.card);
        let found = files.pop();
        if !files.is_empty() {
            self.known = None;
            self.lists = Some(CardLists::refused(ChecklistFault::Several));
            return;
        }
        if found.is_some() && found == self.known {
            return;
        }
        self.lists = found.as_ref().map(|(path, ..)| {
            read_blocking(path).map_or_else(
                |error| {
                    regret(&error, "the checklists on the card are not read");
                    CardLists::refused(ChecklistFault::Unreadable)
                },
                |bytes| CardLists::of(&bytes),
            )
        });
        // One that could not be read is tried again, for the card may just be going in.
        let unread = CardLists::refused(ChecklistFault::Unreadable);
        self.known = found.filter(|_| self.lists.as_ref() != Some(&unread));
    }

    /// Puts `lists` on the card, under another name until the whole file is there.
    fn write_blocking(&self, lists: &Checklists) -> Result<(), StorageError> {
        if lists.groups.is_empty() || !files_blocking(&self.card).is_empty() {
            return Ok(());
        }
        let path = self.card.join(NAME);
        let bytes = write(lists).map_err(|fault| StorageError::Checklists {
            path: path.clone(),
            fault,
        })?;
        let part = path.with_extension("new");
        std::fs::write(&part, bytes).map_err(at(&part))?;
        std::fs::rename(&part, &path).map_err(at(&path))
    }
}

/// The files of checklists in the root of the `card`. A card that is not in has none.
fn files_blocking(card: &Path) -> Vec<Found> {
    let entries = std::fs::read_dir(card).into_iter().flatten();
    let files = entries.filter_map(|entry| {
        let path = entry.ok()?.path();
        let hidden = path.file_name()?.to_str()?.starts_with('.');
        let ending = path.extension()?.eq_ignore_ascii_case(ENDING);
        if hidden || !ending {
            return None;
        }
        let file = std::fs::metadata(&path).ok().filter(Metadata::is_file)?;
        Some((path, file.len(), file.modified().ok()))
    });
    files.collect()
}

fn read_blocking(path: &Path) -> Result<Vec<u8>, StorageError> {
    let file = File::open(path).map_err(at(path))?;
    let mut bytes = Vec::new();
    // One byte more than there may be tells whoever reads the file that it is too long.
    file.take(LONGEST as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(at(path))?;
    Ok(bytes)
}
