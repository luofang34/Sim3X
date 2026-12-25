//! The options as a person gives them, on the command line and in the environment.

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::net::{AddrParseError, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::SystemTime;

use sim_glass_link::DEFAULT_PORT;
use sim3x_avionics::sensed::failures::{Failure, UnreadFailure};
use sim3x_panel::{navigation_data, unit_folder};
use thiserror::Error;

use super::{FAULT_OPTION, Keeps, Options};

/// Environment variable with the address other devices reach the panel at, or `off`.
const LINK: &str = "SIMULATE_GLASS_LINK";
/// Environment variable with how loud the panel is, a percentage, or `off`.
const SOUND: &str = "SIMULATE_GLASS_SOUND";
/// Environment variable with the folder for the panel's memory and its card, or `off`.
const FOLDER: &str = "SIMULATE_PANEL_DIR";
/// Environment variable naming the directories navigation data and charts are read from
/// first.
const DATA: &str = "SIMULATE_NAVDATA_DIR";
/// The option that keeps every panel of the simulator to this computer.
const NO_LINK: &str = "--no-panel-bridge";

/// Why the options cannot be followed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OptionsError {
    /// The address to listen on is none.
    #[error("{LINK} is \"{value}\", which is neither an address with a port nor \"off\"")]
    Address {
        /// What was given.
        value: String,
        /// What is wrong with it.
        source: AddrParseError,
    },
    /// What stands behind the option is no failure.
    #[error(
        "{FAULT_OPTION} {written}: {source}. What can fail:\n{}",
        Failure::manual()
    )]
    Fault {
        /// What was given.
        written: String,
        /// What is wrong with it.
        source: UnreadFailure,
    },
    /// The option ends the command line.
    #[error(
        "{FAULT_OPTION} needs a NAME[@SECONDS]. What can fail:\n{}",
        Failure::manual()
    )]
    FaultWithoutName,
}

impl Options {
    /// What a person asks for with the command-line `arguments` and with the environment,
    /// where `variable` looks a name up. What they leave open is as the panel is meant to
    /// be: heard, shown to other devices, and with everything this computer has for it.
    ///
    /// # Errors
    ///
    /// When one of them cannot be read.
    pub fn given(
        arguments: impl IntoIterator<Item = String>,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Self, OptionsError> {
        let text = |name: &str| {
            let value = variable(name).unwrap_or_default();
            value.to_string_lossy().trim().to_owned()
        };
        let mut link = link(text(LINK))?;
        let mut failures = Vec::new();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let (name, value) = argument
                .split_once('=')
                .map_or((argument.as_str(), None), |(name, value)| {
                    (name, Some(value.to_owned()))
                });
            if name == NO_LINK {
                link = None;
            } else if name == FAULT_OPTION {
                let written = value.or_else(|| arguments.next());
                let written = written.ok_or(OptionsError::FaultWithoutName)?;
                let planned = written.parse();
                failures.push(planned.map_err(|source| OptionsError::Fault { written, source })?);
            }
        }
        Ok(Self {
            data: data(&variable(DATA).unwrap_or_default()),
            keeps: keeps(variable(FOLDER)),
            link,
            volume: volume(&text(SOUND)),
            failures,
        })
    }
}

/// The address to listen on, which is every one of this computer unless a person `wanted`
/// another.
fn link(wanted: String) -> Result<Option<SocketAddr>, OptionsError> {
    match wanted.as_str() {
        "" => Ok(Some(SocketAddr::new(
            Ipv4Addr::UNSPECIFIED.into(),
            DEFAULT_PORT,
        ))),
        "off" => Ok(None),
        address => match address.parse() {
            Ok(address) => Ok(Some(address)),
            Err(source) => Err(OptionsError::Address {
                value: wanted,
                source,
            }),
        },
    }
}

/// The loudness a person `wanted`; the whole when that says nothing.
fn volume(wanted: &str) -> f32 {
    if wanted == "off" {
        return 0.0;
    }
    let percent = wanted.trim_end_matches('%').parse::<f32>();
    let percent = percent.ok().filter(|percent| percent.is_finite());
    percent.map_or(1.0, |percent| (percent / 100.0).clamp(0.0, 1.0))
}

fn keeps(folder: Option<OsString>) -> Keeps {
    match folder.filter(|folder| !folder.is_empty()) {
        Some(folder) if folder == "off" => Keeps::Nothing,
        Some(folder) => Keeps::In(PathBuf::from(folder)),
        None => unit_folder("glass-panel").map_or(Keeps::WhileRunning, Keeps::In),
    }
}

/// The directories a person `named`, and the ones this computer has anyway.
fn data(named: &OsString) -> Vec<PathBuf> {
    let named = std::env::split_paths(named).filter(|directory| directory.is_dir());
    named.chain(navigation_data(SystemTime::now())).collect()
}
