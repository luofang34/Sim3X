//! What the unit keeps on the disk of whoever hosts it: its own memory, and a folder that
//! stands for the card in its slot.
//!
//! The card holds flight plans, waypoints and checklists, which come and go with the crew's
//! hands, the data of each flight, pictures of the screen, and databases to be installed.

mod card;
mod checklists;
mod data_log;
mod databases;
mod picture;
mod salvage;
#[cfg(test)]
mod tests;

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sim3x_avionics::Suite;
use sim3x_avionics::checklists::ChecklistFault;
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::memory::Memory;
use tracing::{info, warn};
use web_time::Instant;

use crate::Panel;
use card::Card;
use checklists::ChecklistFile;
use data_log::DataLog;
pub use data_log::DataLogError;
use databases::Databases;
pub use picture::pixels_blocking;

/// How often the unit's memory is written while it changes.
const KEPT_EVERY: Duration = Duration::from_secs(30);

/// Why something was not kept on the disk, or read from it.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// A folder or a file cannot be used.
    #[error("cannot use {}", path.display())]
    Disk {
        /// Which.
        path: PathBuf,
        /// Why.
        #[source]
        source: std::io::Error,
    },
    /// The memory is not whole, or not of a form this unit writes.
    #[error("the memory at {} cannot be used as a whole", path.display())]
    Memory {
        /// Where it is.
        path: PathBuf,
        /// Why.
        #[source]
        source: serde_json::Error,
    },
    /// The checklists of the aircraft are none that a file can hold.
    #[error("no checklists at {}: {}", path.display(), fault.message())]
    Checklists {
        /// Where they were to be.
        path: PathBuf,
        /// Why.
        fault: ChecklistFault,
    },
    /// The data of the flight is not logged.
    #[error("flight data is not logged")]
    Log(#[from] DataLogError),
    /// A picture cannot be read from the graphics processor.
    #[error("the screen cannot be read")]
    Screen(#[from] sim_render::RenderError),
    /// A picture cannot be written.
    #[error("no picture of the screen at {}", path.display())]
    Picture {
        /// Where it was to be.
        path: PathBuf,
        /// Why.
        #[source]
        source: image::ImageError,
    },
}

/// Names what a failure of the disk was about.
fn at(path: &Path) -> impl FnOnce(std::io::Error) -> StorageError + use<> {
    let path = path.to_owned();
    move |source| StorageError::Disk { path, source }
}

/// Makes `folder` on the card if there is none, and never the card itself.
fn folder_blocking(folder: &Path) -> std::io::Result<()> {
    match std::fs::create_dir(folder) {
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        made => made,
    }
}

/// Tells of what went wrong, with what lies behind it.
fn regret(error: &StorageError, lost: &'static str) {
    let error = error as &dyn std::error::Error;
    warn!(error, "{lost}");
}

/// The disk of one unit.
#[derive(Debug)]
pub struct Storage {
    memory: PathBuf,
    kept: Option<Box<Memory>>,
    /// The memory could not be written the last time.
    full: bool,
    looked: Option<Instant>,
    card: Card,
    checklists: ChecklistFile,
    databases: Databases,
    /// The folder of the databases that were installed from the card.
    installed: PathBuf,
    data_log: DataLog,
    pictures: PathBuf,
}

impl Storage {
    /// Keeps everything in `folder`, which is made if there is none: the memory in a file,
    /// the card in the folder `card`, and what is installed from it in the folder `databases`.
    /// A card that is made here is given the checklists of the aircraft.
    ///
    /// # Errors
    ///
    /// When there is no such folder and it cannot be made.
    pub fn open_blocking(folder: &Path) -> Result<Self, StorageError> {
        let card = folder.join("card");
        std::fs::create_dir_all(folder).map_err(at(folder))?;
        let new = match std::fs::create_dir(&card) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists && card.is_dir() => false,
            made => made.map(|()| true).map_err(at(&card))?,
        };
        Ok(Self {
            memory: folder.join("memory.json"),
            kept: None,
            full: false,
            looked: None,
            data_log: DataLog::new(&card),
            pictures: card.join("screenshots"),
            checklists: ChecklistFile::on(card.clone(), new),
            databases: Databases::new(card.clone()),
            installed: folder.join("databases"),
            card: Card::new(card),
        })
    }

    /// Has the crew install databases from the card. Gives the folders to read databases from:
    /// those of the databases installed, and then the `directories` of the host. A unit that
    /// starts again, as [`Updates::restart`](sim3x_avionics::suite::updates::Updates::restart)
    /// asks for, needs this anew. Until it was called the crew is told that nothing can be
    /// installed.
    pub fn databases_blocking(&mut self, directories: Vec<PathBuf>) -> Vec<PathBuf> {
        self.databases
            .install_in_blocking(&self.installed, directories)
    }

    /// What the unit remembered when its power went; none when it is new. A memory with parts
    /// that cannot be read is put aside, so that the next does not take its place, and is given
    /// [without them](Memory::lost).
    pub fn memory_blocking(&mut self) -> Option<Memory> {
        let memory = self.read_blocking().unwrap_or_else(|error| {
            regret(&error, "the memory cannot be read");
            Some(Memory::default())
        })?;
        let lost = memory.lost();
        if lost.is_empty() {
            self.kept = Some(Box::new(memory.clone()));
        } else {
            warn!(lost = lost.join(", "), "the panel starts partly as new");
            let aside = self.memory.with_extension("unusable.json");
            std::fs::rename(&self.memory, aside).ok();
        }
        Some(memory)
    }

    /// `suite` has come on with what was [remembered](Self::memory_blocking). A unit puts some
    /// of it back to what it always starts with, which alone is no reason to write.
    pub fn powered_on(&mut self, suite: &Suite) {
        if self.kept.is_some() && !self.full {
            self.kept = Some(Box::new(suite.memory()));
        }
    }

    fn read_blocking(&self) -> Result<Option<Memory>, StorageError> {
        let path = &self.memory;
        let text = match std::fs::read(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            read => read.map_err(at(path))?,
        };
        let whole = serde_json::from_slice(&text);
        Ok(Some(whole.unwrap_or_else(|source| {
            let path = path.clone();
            let error = StorageError::Memory { path, source };
            regret(&error, "each part of it is read by itself");
            salvage::what_is_left(&text)
        })))
    }

    /// Goes on with the card, the log and the memory for avionics that have power, once for
    /// every frame. What it returns is for them to do.
    pub fn step_blocking(&mut self, suite: &Suite) -> Option<Command> {
        if let Err(error) = self.data_log.step_blocking(suite) {
            regret(&error.into(), "flight data is not logged to this card");
        }
        let since = self.looked.map(|looked| looked.elapsed());
        if since.is_none_or(|since| since > KEPT_EVERY) {
            self.looked = Some(Instant::now());
            self.keep_blocking(suite.memory());
        }
        // Nobody but the crew can do something about a memory that is not kept.
        let full = Command::MemoryFull(self.full);
        self.card_blocking(suite)
            .or_else(|| (suite.status.memory_full != self.full).then_some(full))
    }

    /// Goes on with the card alone, for avionics that are to forget.
    pub fn card_blocking(&mut self, suite: &Suite) -> Option<Command> {
        let card = &mut self.card;
        let files = card.step_blocking(&suite.fms.card, || suite.card_text());
        let files = files.or_else(|| self.checklists.step_blocking(suite));
        files.or_else(|| {
            let databases = self.databases.step_blocking(&suite.updates);
            databases.map(Command::Databases)
        })
    }

    /// Writes down `memory`, unless it is what was written before.
    pub fn keep_blocking(&mut self, memory: Memory) {
        if self.kept.as_deref() == Some(&memory) {
            return;
        }
        let written = self.write_blocking(&memory);
        self.full = written.is_err();
        match written {
            Ok(()) => self.kept = Some(Box::new(memory)),
            Err(error) => regret(&error, "what the panel remembers is not kept"),
        }
    }

    /// Puts a whole memory in the place of the one before, whenever the power goes.
    fn write_blocking(&self, memory: &Memory) -> Result<(), StorageError> {
        let path = &self.memory;
        let text = serde_json::to_vec(memory).map_err(|source| StorageError::Memory {
            path: path.clone(),
            source,
        })?;
        let new = path.with_extension("new");
        std::fs::write(&new, text).map_err(at(&new))?;
        std::fs::rename(&new, path).map_err(at(path))
    }

    /// Saves the screen of `panel` as it was last drawn, if the crew asked for that, and has
    /// the display say so once the picture is on the card.
    pub fn picture_blocking(&self, panel: &mut Panel, gpu: (&wgpu::Device, &wgpu::Queue)) {
        if !panel.take_screenshot_request() {
            return;
        }
        let (screen, size) = panel.screen();
        match picture::save_blocking(gpu, screen, size, &self.pictures) {
            Ok(path) => {
                info!(path = %path.display(), "saved a picture of the screen");
                panel.screenshot_saved();
            }
            Err(error) => regret(&error, "no picture of the screen is saved"),
        }
    }
}
