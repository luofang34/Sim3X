//! FlightGear, the avionics, the panels that show them, and the unit's disk, together.

#[cfg(test)]
mod tests;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use sim_glass_maps::Charts;
use sim3x_avionics::Suite;
use sim3x_flightgear::settings;
use sim3x_navdata::{Parts, Sim3xNavDb};
use sim3x_panel::{PanelLink, Storage, navigation_data, unit_folder};
use tracing::info;

use crate::deck::Deck;
use crate::lines::Lines;
use crate::{Arguments, HostError};

/// The settings are sent this often though none has changed, since FlightGear may have been
/// started again or have missed a line.
const AGAIN: Duration = Duration::from_secs(1);

/// What a step did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stepped {
    /// No record came that could be used.
    Alone,
    /// The avionics took a record, and the pilot has the controls.
    Heard,
    /// The avionics took a record, and moved the controls.
    Moved,
}

/// The flight deck beside FlightGear.
#[derive(Debug)]
pub struct Host {
    lines: Lines,
    deck: Deck,
    link: PanelLink,
    storage: Storage,
    /// Where the navigation data of this computer is, besides what was installed from the
    /// unit's card.
    navdata: Vec<PathBuf>,
    /// Where the navigation data in use is, that installed from the card first.
    directories: Vec<PathBuf>,
    /// The settings sent last, and when.
    set: Option<(String, Instant)>,
}

impl Host {
    /// Loads the navigation data and the unit's memory, and begins to listen for FlightGear
    /// and for the devices that show the panel.
    ///
    /// # Errors
    ///
    /// When an address cannot be listened on, or the unit's folder cannot be used.
    pub fn open_blocking(arguments: &Arguments) -> Result<Self, HostError> {
        let folder = arguments
            .folder
            .clone()
            .or_else(|| unit_folder("flightgear-panel"))
            .ok_or(HostError::NoFolder)?;
        let mut storage = Storage::open_blocking(&folder)?;
        info!(folder = %folder.display(), "the panel keeps its memory and its card");
        let lines = Lines::bind(arguments)?;
        info!(address = %lines.address(), "waiting for FlightGear's records");
        let navdata = if arguments.navdata.is_empty() {
            navigation_data(SystemTime::now())
        } else {
            arguments.navdata.clone()
        };
        let directories = storage.databases_blocking(navdata.clone());
        let database = Sim3xNavDb::from_parts_that_read(Parts::find(&directories));
        let link = PanelLink::listen(arguments.panel, "FlightGear", &files(&directories))?;
        info!(address = %link.address(), "the panel can be shown with sim3x-display");
        let deck = Deck::new(
            storage.memory_blocking(),
            Box::new(database),
            &arguments.failures,
            Instant::now(),
        );
        storage.powered_on(deck.suite());
        Ok(Self {
            lines,
            deck,
            link,
            storage,
            navdata,
            directories,
            set: None,
        })
    }

    /// Where FlightGear's records come in.
    #[must_use]
    pub const fn records_address(&self) -> SocketAddr {
        self.lines.address()
    }

    /// Where the devices that show the panel connect.
    #[must_use]
    pub const fn panel_address(&self) -> SocketAddr {
        self.link.address()
    }

    /// The avionics.
    #[must_use]
    pub const fn suite(&self) -> &Suite {
        self.deck.suite()
    }

    /// Runs until `stop` is set, and then keeps the unit's memory.
    ///
    /// # Errors
    ///
    /// When FlightGear's records can no longer be received.
    pub fn run_blocking(mut self, stop: &AtomicBool) -> Result<(), HostError> {
        let mut ran = Ok(());
        while ran.is_ok() && !stop.load(Ordering::SeqCst) {
            ran = self.step_blocking(Instant::now()).map(|_| ());
        }
        self.storage.keep_blocking(self.deck.suite().memory());
        info!("the panel's memory is kept");
        ran
    }

    /// Waits a little for the next record and has the avionics go on with it, or without it.
    /// Does what the crews at the panels ask, and shows them the outcome. It is `now` as this
    /// begins.
    ///
    /// # Errors
    ///
    /// When FlightGear's records can no longer be received.
    pub fn step_blocking(&mut self, now: Instant) -> Result<Stepped, HostError> {
        let record = self.lines.next_blocking(self.deck.is_deaf(now))?;
        self.link.hear(|action| self.deck.work(action));
        let stepped = match record {
            None => {
                self.deck.go_on(now);
                Stepped::Alone
            }
            Some(record) => match self.deck.hear(&record, now) {
                None => Stepped::Heard,
                Some(controls) => {
                    self.lines.send_controls(&controls.line());
                    Stepped::Moved
                }
            },
        };
        if !self.deck.is_deaf(now) {
            self.set(now);
        }
        if let Some(command) = self.storage.step_blocking(self.deck.suite()) {
            self.deck.command(command);
        }
        self.link.show(self.deck.suite(), self.deck.database());
        if self.deck.suite().updates.restart {
            info!("the panel starts again with the databases that were installed");
            self.restart_blocking();
        } else if let Some(utc_s) = self.deck.first_utc_s() {
            self.learn_time_blocking(utc_s);
        }
        Ok(stepped)
    }

    /// Goes by the time that FlightGear tells first in a flight: only now is it known which
    /// airports are in force, and what the plans that were kept are to be looked up in. A cycle
    /// that begins in flight changes nothing: the avionics keep what they began with.
    fn learn_time_blocking(&mut self, utc_s: i64) {
        if Parts::has_other_airports(&self.directories, utc_s, self.deck.database()) {
            info!("the panel starts again with the airports that are in force on this day");
            self.restart_blocking();
        }
        self.deck.look_up_plans();
    }

    /// Starts the unit again with the databases that are on the disk now and in force.
    fn restart_blocking(&mut self) {
        self.directories = self.storage.databases_blocking(self.navdata.clone());
        let parts = self.deck.utc_s().map_or_else(
            || Parts::find(&self.directories),
            |utc_s| Parts::find_on(&self.directories, utc_s),
        );
        let database = Sim3xNavDb::from_parts_that_read(parts);
        self.deck.restart_with(Box::new(database));
        self.link.restart(&files(&self.directories));
    }

    /// Sends FlightGear the settings when they change, and now and again.
    fn set(&mut self, now: Instant) {
        let line = settings(self.deck.suite());
        let known = self
            .set
            .as_ref()
            .is_some_and(|(sent, at)| *sent == line && now.saturating_duration_since(*at) < AGAIN);
        if !known {
            self.lines.send_settings(&line);
            self.set = Some((line, now));
        }
    }
}

/// The files the devices draw the panel's maps, charts and pages from.
fn files(directories: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Parts::files(directories);
    files.extend(Charts::files(directories));
    files
}
