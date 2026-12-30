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
    /// None when the card did not take a row. It is not asked again. The file is open only
    /// while a row is written: Windows lets nobody take a card on which one is.
    file: Option<PathBuf>,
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
        if !suite.status.display.is_on() || !suite.logs.data_logging || !self.card.is_dir() {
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
        let known = match log.filter(|log| now_s >= log.row_s) {
            Some(Log { file: None, .. }) => return Ok(()),
            Some(Log { file, .. }) => file,
            None => None,
        };
        let failed = |source| DataLogError::Write {
            second: now_s,
            source,
        };
        let known = match known {
            Some(path) => match OpenOptions::new().append(true).open(&path) {
                Ok(file) => Some((path, file)),
                // Another card is in the slot since the last row.
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(source) => return Err(failed(source)),
            },
            None => None,
        };
        let row = suite.log_row();
        let (path, mut file, row) = match known {
            Some((path, file)) => (path, file, row.line()),
            None => {
                let (path, file) = self.begin_blocking()?;
                (path, file, format!("{}\n{}", row.header(), row.line()))
            }
        };
        writeln!(file, "{row}").map_err(failed)?;
        self.log = Some(Log {
            file: Some(path),
            row_s: now_s,
        });
        Ok(())
    }

    /// Begins the file with the first number that is free.
    fn begin_blocking(&self) -> Result<(PathBuf, File), DataLogError> {
        folder_blocking(&self.folder).map_err(|source| DataLogError::Begin {
            path: self.folder.clone(),
            source,
        })?;
        for number in 1..=FILES {
            let path = self.folder.join(format!("log_{number:04}.csv"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((path, file)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(source) => return Err(DataLogError::Begin { path, source }),
            }
        }
        Err(DataLogError::Full(self.folder.clone()))
    }
}
