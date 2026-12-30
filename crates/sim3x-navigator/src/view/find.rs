//! What stands on the pages of the radios.

use sim3x_lines::StationIdent;

use crate::action::FindKey;
use crate::frequency::{Frequency, Side};
use crate::keyboard::KeySet;
use crate::name::{NAME_PLACES, NameEntry};
use crate::navigator::Navigator;
use crate::pages::{Page, Purpose};
use crate::radios::OwnFrequency;
use crate::radios::dial::FrequencyEntry;
use crate::stations::{Entry, Filter, Offer};
use crate::text::Text;
use crate::view::LINES_IN_VIEW;
use crate::view::angle::Angle;
use crate::view::page::PageView;

/// The keypad page of a radio (NTN-015, NTN-016).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialView {
    /// What is being entered.
    pub entry: FrequencyEntry,
    /// The key 'XFER' is there.
    pub has_transfer: bool,
    /// The key 'MON', and whether its bar is green. None where there is no such key.
    pub monitor: Option<bool>,
    /// The crew is asked whether the frequency in the field is meant (NTN-022).
    pub asks: bool,
}

impl DialView {
    /// The question, before the frequency. The words are ours.
    pub const QUESTION: &str = "Not a frequency. Use this one?";

    /// Its title.
    pub const fn title(&self) -> &'static str {
        match (self.has_transfer, self.entry.side()) {
            (true, Side::Com) => "COM Standby",
            (true, Side::Nav) => "NAV Standby",
            (false, _) => "Frequency",
        }
    }
}

/// The page behind 'Find'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindView {
    /// The radio.
    pub side: Side,
    /// Its keys.
    pub keys: [FindKey; 4],
}

impl FindView {
    /// Its title.
    pub const fn title(&self) -> &'static str {
        match self.side {
            Side::Com => "Find COM Frequencies",
            Side::Nav => "Find NAV Frequencies",
        }
    }
}

/// The frequencies that were tuned lately (NTN-026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecentView {
    /// The radio.
    pub side: Side,
    /// Those in view.
    pub lines: [Option<Frequency>; LINES_IN_VIEW],
}

impl RecentView {
    /// Its title.
    pub const fn title(&self) -> &'static str {
        match self.side {
            Side::Com => "Recent COM FREQs",
            Side::Nav => "Recent NAV FREQs",
        }
    }
}

/// An entry of a list of stations or frequencies (NTN-028).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntryLine {
    /// What the databases have of it.
    pub entry: Entry,
    /// The bearing to it, counted as the crew wants it.
    pub bearing: Option<Angle>,
}

impl EntryLine {
    /// The words of its key when it leads to several frequencies (NTN-029).
    pub const SEVERAL: &str = "Multiple FREQ";
    /// The words of its key when there is more to read (NTN-032).
    pub const MORE: &str = "More Information";

    /// The frequency on its key, if it has one.
    pub const fn frequency(&self) -> Option<Frequency> {
        match self.entry.offer {
            Offer::One(frequency, _) => Some(frequency),
            Offer::Several => None,
        }
    }

    /// Whether it has the key for more.
    pub const fn has_more(&self) -> bool {
        matches!(self.entry.offer, Offer::One(_, Some(_)))
    }
}

/// The nearest stations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearestFrequenciesView {
    /// What the list has (NTN-030, NTN-031).
    pub filter: Filter,
    /// Those in view. Without a position there are none.
    pub lines: [Option<EntryLine>; LINES_IN_VIEW],
}

/// The frequencies of a station.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationView {
    /// The station.
    pub station: StationIdent,
    /// Those in view.
    pub lines: [Option<EntryLine>; LINES_IN_VIEW],
}

/// All that is known of a frequency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetailsView {
    /// The station.
    pub station: StationIdent,
    /// The frequency, which is a key.
    pub frequency: Frequency,
    /// What is known. None once the databases do not tell it any more.
    pub details: Option<Text<48>>,
}

/// The stations of the flight plan (sec. 3.3.1.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanView {
    /// The radio.
    pub side: Side,
    /// There is a plan.
    pub has_plan: bool,
    /// Those in view. Without a position there are none.
    pub lines: [Option<EntryLine>; LINES_IN_VIEW],
}

impl PlanView {
    /// What stands there without a plan (NTN-034). The words are ours.
    pub const EMPTY: &str = "No active flight plan";
}

/// The frequencies of the crew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnsView {
    /// The radio.
    pub side: Side,
    /// Those in view, each with a key 'Edit'.
    pub lines: [Option<OwnFrequency>; LINES_IN_VIEW],
}

impl OwnsView {
    /// What stands there while there are none.
    pub const EMPTY: &str = "No user frequencies";
    /// The key for one more (NTN-037).
    pub const ADD: &str = "Add User Frequency";

    /// Its title.
    pub const fn title(&self) -> &'static str {
        match self.side {
            Side::Com => "User COM FREQs",
            Side::Nav => "User NAV FREQs",
        }
    }
}

/// An own frequency that is being entered or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnView {
    /// It is in the list already.
    pub is_stored: bool,
    /// The name on the key 'Name'.
    pub name: Text<NAME_PLACES>,
    /// The frequency on the key 'Frequency'.
    pub frequency: Option<Frequency>,
}

/// The keyboard with the name that is being entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameView {
    /// The name.
    pub entry: NameEntry,
    /// The keys in view.
    pub keys: KeySet,
}

impl Navigator {
    /// What stands on `page` if it is one of the radios.
    pub(super) fn radio_page(&self, page: Page) -> Option<PageView> {
        Some(match page {
            Page::Dial(dial) => {
                let is_standby = dial.purpose == Purpose::Standby;
                let has_monitor = is_standby && dial.entry.side() == Side::Com;
                PageView::Dial(DialView {
                    entry: dial.entry,
                    has_transfer: is_standby,
                    monitor: has_monitor.then_some(self.session.tuner.monitors),
                    asks: dial.asks.is_some(),
                })
            }
            Page::Find(side) => PageView::Find(FindView {
                side,
                keys: FindKey::ALL,
            }),
            Page::Recent(side, _) => PageView::Recent(RecentView {
                side,
                lines: self.in_view(self.memory.radios.lists(side).recent),
            }),
            Page::NearestFrequencies(filter, _) => {
                PageView::NearestFrequencies(NearestFrequenciesView {
                    filter,
                    lines: self.entry_lines(),
                })
            }
            Page::Station(_, station, _) => PageView::Station(StationView {
                station,
                lines: self.entry_lines(),
            }),
            Page::Details(_, station, frequency) => PageView::Details(DetailsView {
                station,
                frequency,
                details: self.details(station, frequency),
            }),
            Page::PlanFrequencies(side, _) => PageView::Plan(PlanView {
                side,
                has_plan: self.plan_count() > 0,
                lines: self.entry_lines(),
            }),
            Page::OwnList(side, _) => PageView::Owns(OwnsView {
                side,
                lines: self.in_view(self.memory.radios.lists(side).own),
            }),
            Page::Own(_, draft) => PageView::Own(OwnView {
                is_stored: draft.place.is_some(),
                name: draft.name,
                frequency: draft.frequency,
            }),
            Page::OwnName(_, entry) => PageView::OwnName(NameView {
                entry,
                keys: self.memory.settings.keyboard.keys(self.session.key_set),
            }),
            _ => return None,
        })
    }

    /// The stations or frequencies in view.
    pub(super) fn entry_lines(&self) -> [Option<EntryLine>; LINES_IN_VIEW] {
        self.in_view(self.entries()).map(|entry| {
            entry.map(|entry| EntryLine {
                entry,
                bearing: self.angle(entry.bearing),
            })
        })
    }

    /// The part of a list that is in its window.
    fn in_view<T, const N: usize>(&self, list: [Option<T>; N]) -> [Option<T>; LINES_IN_VIEW] {
        let first = self
            .list()
            .map_or(0, |(scroll, rows)| scroll.first(rows, LINES_IN_VIEW));
        let mut shown = list.into_iter().flatten().skip(first);
        core::array::from_fn(|_| shown.next())
    }

    fn details(&self, station: StationIdent, frequency: Frequency) -> Option<Text<48>> {
        let mut entries = self.entries().into_iter().flatten();
        entries.find_map(|entry| match entry.offer {
            Offer::One(one, details) if entry.station == station && one == frequency => details,
            _ => None,
        })
    }
}
