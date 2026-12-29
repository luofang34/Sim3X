//! The search for a frequency on the screen.

use sim3x_lines::StationIdent;

use super::{Ink, Lit};
use crate::choices::{Distance, DistanceUnit};
use crate::find::{Entry, Frequency, Offer};
use crate::navigation::whole_degrees;
use crate::place::Band;
use crate::radio::SecondRadio;
use crate::search::{Category, IDENT_SIGNS, Item, Search};
use crate::text::Text;

/// The search for a frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchView {
    /// The radio it is for.
    pub band: Band,
    /// What is to be selected, above everything else.
    pub title: &'static str,
    /// The place of what is shown in its list, counted from one, and how long the list is.
    pub place: Option<[usize; 2]>,
    /// What the list is.
    pub head: Head,
    /// What stands in the window.
    pub shown: Shown,
}

/// What a list of the search is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    /// One of the categories, by its name.
    Category {
        /// The name.
        name: &'static str,
        /// The outer knob leads to one before it, and to one after it.
        has_more: [bool; 2],
    },
    /// The frequencies of this station.
    Station(StationIdent),
}

/// What stands in the window of the search.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shown {
    /// The databases have not answered yet.
    Nothing,
    /// The place for a new frequency of the crew.
    New,
    /// Why there is nothing to select.
    Why(&'static str),
    /// The name of a station that is to be looked up.
    Ident {
        /// Its signs, with a blank where there is none.
        signs: [char; IDENT_SIGNS],
        /// The one that the inner knob changes, while it is being entered.
        cursor: Option<usize>,
    },
    /// A frequency.
    Frequency {
        /// It.
        frequency: Frequency,
        /// What it is for.
        name: Text<24>,
    },
    /// A station.
    Station {
        /// What it is called.
        station: StationIdent,
        /// The name of the place.
        name: Text<24>,
        /// How far it is.
        distance: Option<Lit<Distance>>,
        /// The bearing to it, whole degrees from 1 to 360.
        bearing: Option<Lit<u16>>,
        /// Its frequency, if it has only one. The guide does not show where that stands.
        frequency: Option<Frequency>,
    },
}

/// What comes from the position by satellite is magenta (RSC-012).
const fn magenta<T: Copy>(value: T) -> Lit<T> {
    Lit {
        value,
        ink: Ink::Magenta,
    }
}

impl SecondRadio {
    pub(super) fn search_view(&self, band: Band) -> SearchView {
        let search = self.search(band);
        let found = self.found(band);
        let is_by_frequency = search.station().is_some()
            || matches!(search.category, Category::Recent | Category::Own);
        SearchView {
            band,
            title: if is_by_frequency {
                "Select Frequency"
            } else {
                "Select Waypoint"
            },
            place: found.map(|(_, place)| place),
            head: search
                .station()
                .map_or_else(|| self.category_head(band, search.category), Head::Station),
            shown: match found {
                Some((item, _)) => shown(
                    item,
                    search.station().is_some(),
                    self.memory.choices.distance,
                ),
                None => self.why_nothing(band, search),
            },
        }
    }

    fn category_head(&self, band: Band, category: Category) -> Head {
        let all = Category::all(band, self.setup.hears_position);
        Head::Category {
            name: category.as_str(),
            has_more: [all.first(), all.last()].map(|end| end != Some(&category)),
        }
    }

    /// What stands there while the list has no entry. The words for the lists that are empty
    /// are assumed; those for what is missing are in "Frequency Search Errors" of 190-02766-02.
    fn why_nothing(&self, band: Band, search: &Search) -> Shown {
        let is_station = search.station().is_some();
        match search.category {
            Category::Recent if !is_station => return Shown::Why("No recent frequencies"),
            Category::Own if !is_station => return Shown::Why("No user frequencies"),
            _ => {}
        }
        if self.inputs.lacks_database {
            return Shown::Why("No database present");
        }
        match search.category {
            Category::Database if !is_station => Shown::Ident {
                signs: search.ident.map(char::from),
                cursor: search.typing.map(|typing| typing.cursor),
            },
            Category::Nearest(_) if !is_station && !self.inputs.has_position => {
                Shown::Why("No GPS position")
            }
            _ if self.list(band).is_none() => Shown::Nothing,
            _ if is_station => Shown::Why("No frequencies found"),
            _ => Shown::Why("None within 200 NM"),
        }
    }
}

/// How `item` stands in the window. A line of the frequencies of a station is a frequency.
fn shown(item: Item, is_of_station: bool, unit: DistanceUnit) -> Shown {
    match item {
        Item::Channel(frequency, label) => Shown::Frequency {
            frequency,
            name: label.widened(),
        },
        Item::Own(own) => Shown::Frequency {
            frequency: Frequency::Com(own.channel),
            name: own.name.widened(),
        },
        Item::New => Shown::New,
        Item::Entry(Entry {
            offer: Offer::One(frequency),
            name,
            ..
        }) if is_of_station => Shown::Frequency { frequency, name },
        Item::Entry(entry) => Shown::Station {
            station: entry.station,
            name: entry.name,
            distance: entry.way.map(|way| magenta(unit.of(way.distance))),
            bearing: entry.way.map(|way| magenta(whole_degrees(way.bearing, 0))),
            frequency: match entry.offer {
                Offer::One(frequency) => Some(frequency),
                Offer::Several => None,
            },
        },
    }
}
