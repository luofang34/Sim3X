//! The databases on the memory card, and putting them in the place of those aboard.
//!
//! The avionics have no files of their own. The host tells what is on the card and what is
//! aboard, copies one database after the other as the crew asks, and tells how each went.
//! The unit goes on with those it began with until it starts again.

#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::navdata::{Edition, Holds};
use crate::refusal::{PlanRefusal, Refusal};

/// A database as a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    /// Its cycle and its days.
    pub edition: Edition,
    /// Its size, which tells two apart that do not say when they are of.
    pub bytes: u64,
}

impl Issue {
    fn is_as_new_as(&self, other: &Self) -> bool {
        match (self.edition.effective_utc_s, other.edition.effective_utc_s) {
            (Some(own), Some(other)) => own >= other,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => self.bytes == other.bytes,
        }
    }
}

/// A database on the card, beside the one aboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered {
    /// The name of its file.
    pub file: String,
    /// What it covers.
    pub coverage: String,
    /// What is in it.
    pub holds: Holds,
    /// The one on the card; none when its file is damaged.
    pub on_card: Option<Issue>,
    /// The one aboard.
    pub aboard: Option<Issue>,
}

impl Offered {
    /// Whether the one aboard is as new as the one on the card.
    #[must_use]
    pub fn is_current(&self) -> bool {
        let pair = self.aboard.as_ref().zip(self.on_card.as_ref());
        pair.is_some_and(|(aboard, on_card)| aboard.is_as_new_as(on_card))
    }

    /// Whether the one on the card should be installed.
    #[must_use]
    pub fn is_newer(&self) -> bool {
        self.on_card.is_some() && !self.is_current()
    }

    /// Whether the one aboard is newer than the one on the card.
    #[must_use]
    pub fn is_outdated(&self) -> bool {
        let pair = self.aboard.as_ref().zip(self.on_card.as_ref());
        pair.is_some_and(|(aboard, on_card)| !on_card.is_as_new_as(aboard))
    }
}

/// What is in the slot, as far as databases go.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DatabaseSlot {
    /// The host has not told yet.
    #[default]
    Unknown,
    /// No card.
    Empty,
    /// A card, but nothing can be installed: the host has no place for it.
    Fixed,
    /// A card with these databases, or with none.
    Card(Vec<Offered>),
}

impl DatabaseSlot {
    fn offered(&self) -> &[Offered] {
        match self {
            Self::Card(offered) => offered,
            Self::Unknown | Self::Empty | Self::Fixed => &[],
        }
    }

    /// The database of `file`.
    fn offer(&self, file: &str) -> Option<&Offered> {
        self.offered().iter().find(|offered| offered.file == file)
    }
}

/// How installing a database ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateOutcome {
    /// It is aboard.
    Installed,
    /// The file is damaged or cut short.
    Damaged,
    /// The card could not be read.
    CardFault,
    /// The unit could not store it.
    StorageFault,
}

impl UpdateOutcome {
    /// What the pilot is told. Whatever went wrong, the database aboard is as it was.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Installed => "Installed",
            Self::Damaged => "Not updated: the file is damaged",
            Self::CardFault => "Not updated: the card cannot be read",
            Self::StorageFault => "Not updated: it cannot be stored",
        }
    }
}

/// Works the update of the databases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DatabaseCommand {
    /// The host: this is in the slot.
    Slot(DatabaseSlot),
    /// The host: so many percent of the database under way are copied.
    Copied(u8),
    /// The host: the database under way ended so.
    Ended(UpdateOutcome),
    /// Installs the database of a file.
    Update(String),
    /// Installs all that are newer on the card.
    UpdateAll,
    /// The crew is done. With something installed the unit starts again.
    Finish,
}

/// How a database on the card stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Nobody asked for it.
    Offered,
    /// It waits for its turn.
    Waiting,
    /// So many percent of it are copied.
    Copying(u8),
    /// It was asked for, and that ended so.
    Ended(UpdateOutcome),
}

/// The databases on the card.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Updates {
    /// What is in the slot.
    pub slot: DatabaseSlot,
    /// The files to be installed. The first is under way.
    queue: Vec<String>,
    percent: u8,
    outcomes: Vec<(String, UpdateOutcome)>,
    installed: bool,
    /// The card had databases as power came on, and the crew has not been through them.
    pub waiting: bool,
    /// The unit is to start again, with what was installed.
    pub restart: bool,
}

impl Updates {
    /// The databases on the card.
    #[must_use]
    pub fn offered(&self) -> &[Offered] {
        self.slot.offered()
    }

    /// The file the host is to install now.
    #[must_use]
    pub fn wanted(&self) -> Option<&str> {
        self.queue.first().map(String::as_str)
    }

    /// How many are still to be installed, the one under way included.
    #[must_use]
    pub const fn left(&self) -> usize {
        self.queue.len()
    }

    /// Whether anything was installed that the unit does not use yet.
    #[must_use]
    pub const fn has_installed(&self) -> bool {
        self.installed
    }

    /// Whether something on the card should be installed that has not been asked for, or that
    /// was and may go in the next time.
    #[must_use]
    pub fn has_newer(&self) -> bool {
        self.newer().next().is_some()
    }

    fn newer(&self) -> impl Iterator<Item = &Offered> {
        let newer = self.offered().iter().filter(|offered| offered.is_newer());
        // The host may not have compared the card yet with what was just installed.
        let done = Standing::Ended(UpdateOutcome::Installed);
        newer.filter(move |offered| {
            let queued = self.queue.contains(&offered.file);
            !queued && self.standing(&offered.file) != done && self.is_whole(offered)
        })
    }

    /// Whether the file of `offered` is whole, as far as it is known. One that is not cannot be
    /// installed, however often it is tried.
    #[must_use]
    pub fn is_whole(&self, offered: &Offered) -> bool {
        let damaged = Standing::Ended(UpdateOutcome::Damaged);
        offered.on_card.is_some() && self.standing(&offered.file) != damaged
    }

    /// How the database of `file` stands.
    #[must_use]
    pub fn standing(&self, file: &str) -> Standing {
        match self.queue.iter().position(|queued| queued == file) {
            Some(0) => return Standing::Copying(self.percent),
            Some(_) => return Standing::Waiting,
            None => {}
        }
        let ended = self.outcomes.iter().find(|(of, _)| of == file);
        ended.map_or(Standing::Offered, |(_, outcome)| Standing::Ended(*outcome))
    }

    /// Does `command`.
    ///
    /// # Errors
    ///
    /// When the card has no such database, has nothing newer, or is in use.
    pub(super) fn command(&mut self, command: DatabaseCommand) -> Result<(), Refusal> {
        match command {
            DatabaseCommand::Slot(slot) => {
                let before = core::mem::replace(&mut self.slot, slot);
                // A card that is put in later is looked at when the crew asks for the page.
                if before == DatabaseSlot::Unknown {
                    self.waiting = !self.offered().is_empty();
                }
                self.forget_other_files(&before);
            }
            DatabaseCommand::Copied(percent) => self.percent = percent.min(100),
            DatabaseCommand::Ended(outcome) => {
                if !self.queue.is_empty() {
                    let file = self.queue.remove(0);
                    self.forget(&file);
                    self.outcomes.push((file, outcome));
                    self.percent = 0;
                }
                // One that was broken off may be aboard all the same.
                self.installed |= outcome == UpdateOutcome::Installed;
            }
            DatabaseCommand::Update(file) => {
                let mut offered = self.offered().iter();
                let whole = |one: &Offered| one.file == file && self.is_whole(one);
                offered.any(whole).then_some(()).ok_or(self.absent())?;
                self.enqueue(file);
            }
            DatabaseCommand::UpdateAll => {
                let files: Vec<String> = self.newer().map(|one| one.file.clone()).collect();
                if files.is_empty() {
                    return Err(self.absent());
                }
                for file in files {
                    self.enqueue(file);
                }
            }
            DatabaseCommand::Finish => {
                if !self.queue.is_empty() {
                    return Err(PlanRefusal::CardBusy.into());
                }
                self.waiting = false;
                self.restart = self.has_installed();
            }
        }
        Ok(())
    }

    /// Asks the host for nothing more.
    pub(super) fn break_off(&mut self) {
        self.queue.clear();
        self.percent = 0;
    }

    /// Why there is nothing to install.
    fn absent(&self) -> Refusal {
        match self.slot {
            DatabaseSlot::Unknown | DatabaseSlot::Empty => PlanRefusal::NoCard.into(),
            DatabaseSlot::Fixed | DatabaseSlot::Card(_) => Refusal::NoSuchItem,
        }
    }

    fn enqueue(&mut self, file: String) {
        if !self.queue.contains(&file) {
            self.forget(&file);
            self.queue.push(file);
        }
    }

    /// Another card may have a database that is newer still than the one installed, or a whole
    /// one in the place of one that was not. `before` is what was in the slot until now.
    fn forget_other_files(&mut self, before: &DatabaseSlot) {
        let mut outcomes = core::mem::take(&mut self.outcomes);
        outcomes.retain(|(file, outcome)| {
            let now = self.slot.offer(file);
            let issue = |offered: Option<&Offered>| offered.and_then(|one| one.on_card.clone());
            match outcome {
                UpdateOutcome::Installed => !now.is_some_and(Offered::is_newer),
                UpdateOutcome::Damaged => {
                    issue(now).is_some() && issue(now) == issue(before.offer(file))
                }
                // It says nothing of the file, and is told until the next try.
                UpdateOutcome::CardFault | UpdateOutcome::StorageFault => true,
            }
        });
        self.outcomes = outcomes;
    }

    fn forget(&mut self, file: &str) {
        self.outcomes.retain(|(of, _)| of != file);
    }
}
