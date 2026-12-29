//! The airspaces near the aircraft or in its way (sec. 12.8).

use sim3x_lines::Refused;

use crate::info::{InfoPage, Service};
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::settings::{Airspace, Alerts};
use crate::text::Text;

/// How many of them the unit is told.
pub const AIRSPACES: usize = 25;
/// How many frequencies of one.
pub const AIRSPACE_SERVICES: usize = 16;

/// An airspace, or the part of one that has these limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirspaceSector {
    /// Its name.
    pub name: Text<24>,
    /// Its class, as it stands in its sign (fig. 12-18).
    pub sign: Text<8>,
    /// The switch for its alerts. None for one whose alerts are always on (NSY-030).
    pub switch: Option<Airspace>,
    /// Its floor and its ceiling above mean sea level, feet. A floor of zero is the ground.
    pub limits_ft: [f64; 2],
}

/// How an airspace stands to the aircraft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AirspaceStatus {
    /// The aircraft is in it.
    Inside,
    /// It is entered within ten minutes.
    Ahead,
    /// That, and it is less than two nautical miles away.
    AheadAndNear,
    /// It is less than two nautical miles away.
    Near,
}

/// An airspace of which the crew has to know.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearAirspace {
    /// It.
    pub sector: AirspaceSector,
    /// How it stands to the aircraft.
    pub status: AirspaceStatus,
    /// Seconds until the aircraft enters it, if it is ahead.
    pub entry_s: Option<f64>,
}

/// What the unit is told of airspaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Airspaces {
    /// There is a database of them.
    pub has_database: bool,
    /// Those of which the crew has to know, the one that matters first at the beginning.
    pub near: [Option<NearAirspace>; AIRSPACES],
    /// The one that the unit [asks about](Navigator::asks_airspace).
    pub asked: Option<AirspaceFacts>,
}

/// What is known of an airspace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirspaceFacts {
    /// It.
    pub sector: AirspaceSector,
    /// Who controls it.
    pub contact: Text<24>,
    /// How it stands to the aircraft now, and the seconds until that enters it. None once the
    /// aircraft has gone by.
    pub standing: Option<(AirspaceStatus, Option<f64>)>,
    /// The frequencies of whoever controls it.
    pub services: [Option<Service>; AIRSPACE_SERVICES],
}

impl Navigator {
    /// Which airspaces the unit wants to know of: those of the kinds and with the buffer that the
    /// crew has chosen. They are watched on every page, for the messages.
    pub fn watches_airspaces(&self) -> Option<Alerts> {
        self.is_started().then_some(self.memory.settings.alerts)
    }

    /// The airspace of which the page that is shown tells everything.
    pub fn asks_airspace(&self) -> Option<AirspaceSector> {
        match self.session.pages.shown {
            Page::Info(page) if self.is_started() => page.airspace(),
            _ => None,
        }
    }

    /// Those of which the crew has to know.
    pub(crate) fn airspaces(&self) -> impl Iterator<Item = &NearAirspace> {
        let told = self.inputs.airspaces.as_ref();
        told.into_iter().flat_map(|told| told.near.iter().flatten())
    }

    /// What is known of the one that is shown.
    pub(crate) fn airspace_facts(&self) -> Option<&AirspaceFacts> {
        let asked = self.asks_airspace()?;
        let facts = self.inputs.airspaces.as_ref()?.asked.as_ref();
        facts.filter(|facts| facts.sector == asked)
    }

    /// Opens the page of the one in the `nth` place of the list.
    pub(super) fn show_airspace(&mut self, nth: usize) -> Result<(), Refused> {
        let near = self.airspaces().nth(nth);
        let sector = near.ok_or(Refused::KeyInhibited)?.sector;
        self.session
            .pages
            .open(Page::Info(InfoPage::Airspace(sector)));
        Ok(())
    }
}
