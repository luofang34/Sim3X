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
#[cfg(test)]
mod tests;

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Instant;

use avionics_memory::{MemoryError, MemoryFile};
use sim3x_avionics::Suite;
use sim3x_avionics::checklists::ChecklistFault;
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::memory::Memory;
use tracing::{info, warn};

use crate::Panel;
use card::Card;
use checklists::ChecklistFile;
use data_log::DataLog;
pub use data_log::DataLogError;
use databases::Databases;
pub use picture::{asked_picture_blocking, pixels_blocking};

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
    /// A picture cannot be made a file, or a file is no picture.
    #[error("no picture of the screen")]
    Picture(#[from] image::ImageError),
    /// The card has all the pictures it can hold.
    #[error("there are too many pictures in {}", path.display())]
    Pictures {
        /// Where they are.
        path: PathBuf,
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
fn regret(error: &(dyn std::error::Error + 'static), lost: &'static str) {
    warn!(error, "{lost}");
}

/// Tells of a memory that was not kept.
fn tell(kept: Result<(), MemoryError>) {
    if let Err(error) = kept {
        regret(&error, "what is remembered is not kept");
    }
}

/// The disk of one unit.
#[derive(Debug)]
pub struct Storage {
    memory: MemoryFile<Memory>,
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
            memory: MemoryFile::in_folder(folder, "memory"),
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
        let read = self.memory.read_blocking()?;
        if let Some(damage) = &read.damage {
            regret(damage, "each part of the memory is read by itself");
        }
        // A file that is read as a whole can still have parts in which nothing stands.
        let lost = read.memory.lost();
        if !lost.is_empty() {
            warn!(lost = lost.join(", "), "the panel starts partly as new");
            if let Err(error) = self.memory.put_aside_blocking() {
                regret(&error, "the memory is not put aside yet");
            }
        }
        Some(read.memory)
    }

    /// `suite` has come on with what was [remembered](Self::memory_blocking). A unit puts some
    /// of it back to what it always starts with, which alone is no reason to write.
    pub fn powered_on(&mut self, suite: &Suite) {
        self.memory.begins_with(suite.memory());
    }

    /// Goes on with the card, the log and the memory for avionics that have power, once for
    /// every frame. What it returns is for them to do.
    pub fn step_blocking(&mut self, suite: &Suite) -> Option<Command> {
        if let Err(error) = self.data_log.step_blocking(suite) {
            regret(
                &StorageError::from(error),
                "flight data is not logged to this card",
            );
        }
        let kept = self.memory.step_blocking(Instant::now(), || suite.memory());
        tell(kept);
        // Nobody but the crew can do something about a memory that is not kept.
        let is_full = self.memory.has_failed();
        let full = Command::MemoryFull(is_full);
        self.card_blocking(suite)
            .or_else(|| (suite.status.memory_full != is_full).then_some(full))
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
        tell(self.memory.keep_blocking(memory));
    }

    /// Saves the screen of `panel` as it was last drawn, if the crew asked for that, and has
    /// the display say so once the picture is on the card.
    pub fn picture_blocking(&self, panel: &mut Panel, gpu: (&wgpu::Device, &wgpu::Queue)) {
        let picture = asked_picture_blocking(panel, gpu);
        if picture.is_some_and(|png| self.keep_picture_blocking(&png)) {
            panel.screenshot_saved();
        }
    }

    /// Puts a picture of the screen on the card, which a device beside this one may have sent.
    /// Says whether it is there: what is no picture is not kept.
    pub fn keep_picture_blocking(&self, png: &[u8]) -> bool {
        let kept = picture::keep_blocking(png, &self.pictures);
        match &kept {
            Ok(path) => info!(path = %path.display(), "saved a picture of the screen"),
            Err(error) => regret(error, "no picture of the screen is saved"),
        }
        kept.is_ok()
    }
}
