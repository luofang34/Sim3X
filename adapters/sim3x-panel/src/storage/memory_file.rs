//! What a unit knows without power, in a file that is whole whenever the power goes.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use web_time::Instant;

use super::{StorageError, at, regret, salvage};

/// How often a memory is written while it changes.
const KEPT_EVERY: Duration = Duration::from_secs(30);

/// A memory in a file of its own. Each part of it that is damaged is lost alone.
#[derive(Debug)]
pub struct MemoryFile<T> {
    path: PathBuf,
    /// What stands in it, once that is known.
    kept: Option<Box<T>>,
    /// It could not be written the last time.
    is_full: bool,
    looked: Option<Instant>,
}

impl<T: Serialize + DeserializeOwned + Default + Clone + PartialEq> MemoryFile<T> {
    /// The file of this `name` in `folder`.
    #[must_use]
    pub fn in_folder(folder: &Path, name: &str) -> Self {
        Self {
            path: folder.join(name).with_extension("json"),
            kept: None,
            is_full: false,
            looked: None,
        }
    }

    /// What was kept; none if nothing was. A file that cannot be read as a whole is put aside,
    /// so that the next does not take its place, and of its parts those are given that can be
    /// read by themselves.
    pub fn read_blocking(&mut self) -> Option<T> {
        let text = match std::fs::read(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return None,
            Err(error) => {
                regret(&at(&self.path)(error), "the memory cannot be read");
                self.put_aside_blocking();
                return Some(T::default());
            }
        };
        match serde_json::from_slice::<T>(&text) {
            Ok(memory) => {
                self.kept = Some(Box::new(memory.clone()));
                Some(memory)
            }
            Err(source) => {
                let path = self.path.clone();
                let error = StorageError::Memory { path, source };
                regret(&error, "each part of it is read by itself");
                self.put_aside_blocking();
                Some(salvage::what_is_left(&text))
            }
        }
    }

    /// Leaves the file to whoever wants to look into it. The next memory gets a new one.
    pub(super) fn put_aside_blocking(&mut self) {
        self.kept = None;
        let aside = self.path.with_extension("unusable.json");
        std::fs::rename(&self.path, aside).ok();
    }

    /// The unit has come on with what was read, and knows `memory` now. That alone is no reason
    /// to write.
    pub(super) fn begins_with(&mut self, memory: T) {
        if self.kept.is_some() && !self.is_full {
            self.kept = Some(Box::new(memory));
        }
    }

    /// Whether the memory could not be written the last time.
    pub(super) const fn is_full(&self) -> bool {
        self.is_full
    }

    /// Writes down what `memory` gives when it is time for that. Whoever has power calls this
    /// for every frame.
    pub fn step_blocking(&mut self, memory: impl FnOnce() -> T) {
        let since = self.looked.map(|looked| looked.elapsed());
        if since.is_none_or(|since| since > KEPT_EVERY) {
            self.looked = Some(Instant::now());
            self.keep_blocking(memory());
        }
    }

    /// Writes down `memory`, unless it is what was written before.
    pub fn keep_blocking(&mut self, memory: T) {
        if self.kept.as_deref() == Some(&memory) {
            return;
        }
        let written = self.write_blocking(&memory);
        self.is_full = written.is_err();
        match written {
            Ok(()) => self.kept = Some(Box::new(memory)),
            Err(error) => regret(&error, "what is remembered is not kept"),
        }
    }

    /// Puts a whole memory in the place of the one before, whenever the power goes.
    fn write_blocking(&self, memory: &T) -> Result<(), StorageError> {
        let path = &self.path;
        let text = serde_json::to_vec(memory).map_err(|source| StorageError::Memory {
            path: path.clone(),
            source,
        })?;
        let new = path.with_extension("new");
        std::fs::write(&new, text).map_err(at(&new))?;
        std::fs::rename(&new, path).map_err(at(path))
    }
}
