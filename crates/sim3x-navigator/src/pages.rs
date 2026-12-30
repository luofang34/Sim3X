//! The pages, and the way back from each.

use sim3x_lines::StationIdent;

use crate::database::DATABASES;
use crate::frequency::{Frequency, Side};
use crate::fuel::FuelField;
use crate::hazards::HazardPage;
use crate::home::UtilityPage;
use crate::info::InfoPage;
use crate::map::MapPage;
use crate::name::{NAME_PLACES, NameEntry};
use crate::nearest::NearestPage;
use crate::number::NumberEntry;
use crate::plan::{GuidancePage, PlanPage};
use crate::procedures::ProcedurePage;
use crate::radios::dial::FrequencyEntry;
use crate::scroll::Scroll;
use crate::stations::Filter;
use crate::system::{Amount, Setting, SystemPage};
use crate::text::Text;
use crate::user::UserPage;

/// How many pages the way back holds. No way down is longer.
const DEPTH: usize = 22;

/// A page, with what was done on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Page {
    /// One of those with which it starts.
    Start(StartPage),
    /// The screen that takes no touch while it is cleaned.
    Cleaning,
    /// A keypad for a value of the fuel.
    Fuel(FuelField, NumberEntry),
    /// The capacities behind the keys 'Full' and 'Tabs'.
    Capacities,
    /// The Home page.
    Home(Scroll),
    /// The list of messages.
    Messages(Scroll),
    /// The keypad for a frequency.
    Dial(Dial),
    /// The four ways to find a frequency.
    Find(Side),
    /// Those that were tuned lately.
    Recent(Side, Scroll),
    /// Those of the nearest stations.
    NearestFrequencies(Filter, Scroll),
    /// Those of one station.
    Station(Side, StationIdent, Scroll),
    /// All that is known of one of them.
    Details(Side, StationIdent, Frequency),
    /// Those of the flight plan.
    PlanFrequencies(Side, Scroll),
    /// Those of the crew.
    OwnList(Side, Scroll),
    /// One of them, or a new one.
    Own(Side, Draft),
    /// The keyboard for its name.
    OwnName(Side, NameEntry),
    /// The System page.
    System(Scroll),
    /// One of the pages behind it.
    Settings(SystemPage, Scroll),
    /// The list of a setting.
    Choice(Setting, Scroll),
    /// The keypad of a setting, and whether the number is behind UTC, or west.
    Amount(Amount, NumberEntry, bool),
    /// One that has to do with the flight plan.
    Plan(PlanPage),
    /// The one with the guidance along it, or one that belongs to that.
    Guidance(GuidancePage),
    /// One with what is known of a waypoint.
    Info(InfoPage),
    /// One with what is nearest to the aircraft.
    Nearest(NearestPage),
    /// One with procedures.
    Procedures(ProcedurePage),
    /// The one with the map, or one that belongs to that.
    Map(MapPage),
    /// One of the utilities.
    Utilities(UtilityPage),
    /// One of the Home hazard or service pages.
    Hazards(HazardPage),
    /// One with the waypoints of the crew.
    User(UserPage),
}

/// A page with which the unit starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartPage {
    /// The first.
    Copyright,
    /// The one with software and databases.
    Databases,
    /// The question which databases to take from the card.
    Updates {
        /// Those that are taken.
        chosen: [bool; DATABASES],
    },
    /// The one with the test values for the instruments, and the fuel.
    SelfTest,
}

impl Page {
    /// A page of the system, from its top.
    pub(crate) const fn system(page: SystemPage) -> Self {
        Self::Settings(page, Scroll::at(0))
    }

    /// The radio it belongs to.
    pub(crate) const fn side(self) -> Option<Side> {
        match self {
            Self::Dial(dial) => Some(dial.entry.side()),
            Self::Find(side)
            | Self::Recent(side, _)
            | Self::Station(side, ..)
            | Self::Details(side, ..)
            | Self::PlanFrequencies(side, _)
            | Self::OwnList(side, _)
            | Self::Own(side, _)
            | Self::OwnName(side, _) => Some(side),
            Self::NearestFrequencies(filter, _) => Some(filter.side()),
            Self::Start(_)
            | Self::Cleaning
            | Self::Fuel(..)
            | Self::Capacities
            | Self::Home(_)
            | Self::Messages(_)
            | Self::System(_)
            | Self::Settings(..)
            | Self::Choice(..)
            | Self::Amount(..)
            | Self::Plan(_)
            | Self::Guidance(_)
            | Self::Info(_)
            | Self::Nearest(_)
            | Self::Procedures(_)
            | Self::Map(_)
            | Self::Utilities(_)
            | Self::Hazards(_)
            | Self::User(_) => None,
        }
    }
}

/// The keypad for a frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Dial {
    pub(crate) entry: FrequencyEntry,
    pub(crate) purpose: Purpose,
    /// What waits for the answer of the crew.
    pub(crate) asks: Option<Pending>,
}

/// What a frequency is entered for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// The radio.
    Standby,
    /// The list of the crew.
    Own,
}

/// The key that leaves the keypad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pending {
    /// 'Enter'.
    Enter,
    /// 'XFER'.
    Transfer,
}

/// An own frequency that is being entered or changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Draft {
    /// Its place in the list, if it is in it.
    pub(crate) place: Option<usize>,
    pub(crate) name: Text<NAME_PLACES>,
    pub(crate) frequency: Option<Frequency>,
    pub(crate) is_changed: bool,
}

/// The page that is shown and those before it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pages {
    pub(crate) shown: Page,
    before: [Option<Page>; DEPTH],
}

impl Pages {
    /// `page` as the first of its row.
    pub(crate) const fn first(page: Page) -> Self {
        Self {
            shown: page,
            before: [None; DEPTH],
        }
    }

    /// Opens `page` on the one that is shown.
    pub(crate) fn open(&mut self, page: Page) {
        self.before.rotate_right(1);
        let [last, ..] = &mut self.before;
        *last = Some(self.shown);
        self.shown = page;
    }

    /// The page that is shown and those under it, in the order of the way back.
    pub(crate) fn down(&self) -> impl Iterator<Item = Page> + use<> {
        core::iter::once(self.shown).chain(self.before.into_iter().flatten())
    }

    /// The page to which the way back leads.
    pub(crate) const fn under(&self) -> Option<Page> {
        let [last, ..] = self.before;
        last
    }

    pub(crate) const fn has_way_back(&self) -> bool {
        matches!(self.before, [Some(_), ..])
    }

    /// Goes to the page before. Whether there is one.
    pub(crate) fn back(&mut self) -> bool {
        let [last, ..] = &mut self.before;
        let Some(page) = last.take() else {
            return false;
        };
        self.before.rotate_left(1);
        self.shown = page;
        true
    }
}
