//! Flight data logging: a file of comma-separated values for each time the power comes on with
//! a card in the slot, and for each card that is inserted later, with a row a second.

#[cfg(test)]
mod tests;

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use sim3x_avionics::Suite;

use super::folder_blocking;

/// Files a folder holds.
pub(super) const FILES: u16 = 1_000;
/// Seconds between two rows.
const EVERY_S: f64 = 1.0;

/// Why flight data was not logged.
#[derive(Debug, thiserror::Error)]
pub enum DataLogError {
    /// The folder holds as many files as it can.
    #[error("{} holds {FILES} data files already", .0.display())]
    Full(PathBuf),
    /// A file could not be begun.
    #[error("beginning the data file {}", path.display())]
    Begin {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: std::io::Error,
    },
    /// A row could not be written.
    #[error("writing the row of second {second:.0} to the data file")]
    Write {
        /// Seconds since the avionics had power.
        second: f64,
        /// Why.
        #[source]
        source: std::io::Error,
    },
}

/// Logs the flight data of the avionics it is shown to files on the card.
#[derive(Debug)]
pub(super) struct DataLog {
    card: PathBuf,
    folder: PathBuf,
    /// None without power or a card.
    log: Option<Log>,
}

/// What is logged to the card that is in.
#[derive(Debug)]
struct Log {
    /// None when the card did not take a row. It is not asked again.
    file: Option<File>,
    /// The uptime of the avionics at the last row, seconds.
    row_s: f64,
}

impl DataLog {
    /// Logs to a folder on `card`, which is made with the first file. While `card` is no
    /// folder, there is no card.
    pub(super) fn new(card: &Path) -> Self {
        Self {
            card: card.to_owned(),
            folder: card.join("data_log"),
            log: None,
        }
    }

    /// Writes a row of `suite` if a second has gone since the last. Avionics whose power has
    /// just come on begin a file of their own, and so does a card that was inserted. A dark
    /// display logs nothing.
    ///
    /// # Errors
    ///
    /// When the card does not take the row: once for each time the power comes on or a card is
    /// inserted.
    pub(super) fn step_blocking(&mut self, suite: &Suite) -> Result<(), DataLogError> {
        if !suite.status.display.is_on() || !self.card.is_dir() {
            self.log = None;
            return Ok(());
        }
        let now_s = suite.sensed.uptime_s;
        let gone_s = self.log.as_ref().map(|log| now_s - log.row_s);
        if gone_s.is_some_and(|gone_s| (0.0..EVERY_S).contains(&gone_s)) {
            return Ok(());
        }
        let refused = Log {
            file: None,
            row_s: now_s,
        };
        let log = self.log.replace(refused);
        let (mut file, row) = match log.filter(|log| now_s >= log.row_s) {
            Some(Log { file: None, .. }) => return Ok(()),
            Some(Log {
                file: Some(file), ..
            }) => (file, suite.log_row().line()),
            None => {
                let row = suite.log_row();
                let row = format!("{}\n{}", row.header(), row.line());
                (self.begin_blocking()?, row)
            }
        };
        writeln!(file, "{row}").map_err(|source| DataLogError::Write {
            second: now_s,
            source,
        })?;
        self.log = Some(Log {
            file: Some(file),
            row_s: now_s,
        });
        Ok(())
    }

    /// Begins the file with the first number that is free.
    fn begin_blocking(&self) -> Result<File, DataLogError> {
        folder_blocking(&self.folder).map_err(|source| DataLogError::Begin {
            path: self.folder.clone(),
            source,
        })?;
        for number in 1..=FILES {
            let path = self.folder.join(format!("log_{number:04}.csv"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok(file),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(source) => return Err(DataLogError::Begin { path, source }),
            }
        }
        Err(DataLogError::Full(self.folder.clone()))
    }
}
