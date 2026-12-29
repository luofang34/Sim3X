//! The search for a frequency: its lists, and what the knobs do there.

use sim3x_lines::{Refused, StationIdent};

use crate::editor::Editor;
use crate::find::{Entry, Frequency, Nearest, Offer, Query};
use crate::owned::{OWNED, Own};
use crate::place::{Band, Focus, Page, moved};
use crate::radio::SecondRadio;
use crate::recent::Named;
use crate::text::{LABEL, Text, label};

/// Signs of the name that is looked up (190-02766-02, "Find a COM Frequency").
pub const IDENT_SIGNS: usize = 5;
/// The signs that the inner knob goes through, round and round. Their order is assumed.
const SIGNS: &[u8] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The name that is looked up, with a blank where there is no sign.
pub(crate) type Ident = [u8; IDENT_SIGNS];

/// A list of the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Category {
    /// The channels the radio was on.
    #[default]
    Recent,
    /// The frequencies of the crew.
    Own,
    /// The frequencies of the station with a name that the crew enters.
    Database,
    /// What is around the aircraft.
    Nearest(Nearest),
}

impl Category {
    /// The lists for the radio of `band`, in the order the outer knob goes through them.
    /// Without a line to a navigator there are none of what is around: that they are left out
    /// then is assumed.
    pub(crate) const fn all(band: Band, hears_position: bool) -> &'static [Self] {
        match (band, hears_position) {
            (Band::Com, true) => &[
                Self::Recent,
                Self::Own,
                Self::Database,
                Self::Nearest(Nearest::Airports),
                Self::Nearest(Nearest::Centres),
                Self::Nearest(Nearest::FlightServices),
                Self::Nearest(Nearest::Weather),
            ],
            (Band::Nav, true) => &[
                Self::Recent,
                Self::Own,
                Self::Database,
                Self::Nearest(Nearest::Ranges),
                Self::Nearest(Nearest::Localizers),
            ],
            (_, false) => &[Self::Recent, Self::Own, Self::Database],
        }
    }

    /// Its name.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Recent => "Recent",
            Self::Own => "User",
            Self::Database => "Database",
            Self::Nearest(Nearest::Airports) => "Nearest APT",
            Self::Nearest(Nearest::Centres) => "Nearest ARTCC",
            Self::Nearest(Nearest::FlightServices) => "Nearest FSS",
            Self::Nearest(Nearest::Weather) => "Nearest WX",
            Self::Nearest(Nearest::Ranges) => "Nearest VOR",
            Self::Nearest(Nearest::Localizers) => "Nearest LOC",
        }
    }
}

/// Where the crew is in the search for one radio. It begins there when it is opened again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Search {
    pub(crate) category: Category,
    /// The entry of its list, counted from zero.
    pub(crate) place: usize,
    /// The name to look up.
    pub(crate) ident: Ident,
    /// The name is being entered.
    pub(crate) typing: Option<Typing>,
    /// The station whose frequencies are open, and the place among them.
    station: Option<(StationIdent, usize)>,
    /// The form for a frequency of the crew is open.
    pub(crate) editor: Option<Editor>,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            category: Category::default(),
            place: 0,
            ident: [b' '; IDENT_SIGNS],
            typing: None,
            station: None,
            editor: None,
        }
    }
}

/// A name while it is being entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Typing {
    /// The place that the inner knob changes.
    pub(crate) cursor: usize,
    /// What stood there before.
    before: Ident,
}

/// What stands in the window of the search.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Item {
    /// A channel with what is known of it.
    Channel(Frequency, Text<LABEL>),
    /// A frequency of the crew.
    Own(Own),
    /// The place for a new one.
    New,
    /// A line of what the databases answered.
    Entry(Entry),
}

impl Search {
    /// Gives the name back that stood there before, if one is being entered, and closes the
    /// form.
    pub(crate) const fn cancel(&mut self) {
        self.editor = None;
        if let Some(typing) = self.typing {
            self.ident = typing.before;
            self.typing = None;
        }
    }

    /// Goes back by one page within the search, if there is one.
    pub(crate) const fn back(&mut self) -> bool {
        if let Some(editor) = &mut self.editor {
            if !editor.back() {
                self.editor = None;
            }
            return true;
        }
        let is_within = self.typing.is_some() || self.station.is_some();
        if self.typing.is_some() {
            self.cancel();
        } else {
            self.station = None;
        }
        is_within
    }

    /// The station whose frequencies are open.
    pub(crate) fn station(&self) -> Option<StationIdent> {
        self.station.map(|(station, _)| station)
    }

    fn place(&self) -> usize {
        self.station.map_or(self.place, |(_, place)| place)
    }

    const fn type_from(&mut self, cursor: usize) {
        self.typing = Some(Typing {
            cursor,
            before: self.ident,
        });
    }
}

/// The name in `ident` without its blanks.
fn named(ident: Ident) -> Option<StationIdent> {
    let mut signs = [0; IDENT_SIGNS];
    let mut count = 0_usize;
    let typed = ident.into_iter().filter(|sign| *sign != b' ');
    for (place, sign) in signs.iter_mut().zip(typed) {
        *place = sign;
        count = count.saturating_add(1);
    }
    let name = str::from_utf8(signs.get(..count)?).ok()?;
    StationIdent::new(name).ok()
}

/// `sign` after `clicks` of the knob.
pub(crate) fn turned(sign: u8, clicks: i32) -> u8 {
    let at = SIGNS.iter().position(|one| *one == sign).unwrap_or(0);
    let count = i32::try_from(SIGNS.len()).unwrap_or(1);
    let steps = clicks.rem_euclid(count) as usize;
    let to = at.wrapping_add(steps).checked_rem(SIGNS.len());
    to.and_then(|to| SIGNS.get(to)).copied().unwrap_or(sign)
}

impl SecondRadio {
    /// What the unit wants to know of the databases: only what it shows.
    pub fn query(&self) -> Option<Query> {
        let Page::Search(band) = self.session.pages.top() else {
            return None;
        };
        if !self.is_working() || self.inputs.lacks_database {
            return None;
        }
        let search = self.search(band);
        if let Some(station) = search.station() {
            return Some(Query::Station(band, station));
        }
        match search.category {
            Category::Nearest(what) => self.inputs.has_position.then_some(Query::Nearest(what)),
            Category::Recent | Category::Own | Category::Database => None,
        }
    }

    /// Whether the unit wants to hear where it is: it is on, and there is a line for that.
    pub const fn hears_position(&self) -> bool {
        self.is_working() && self.setup.hears_position
    }

    pub(crate) const fn search(&self, band: Band) -> &Search {
        let [com, nav] = &self.session.searches;
        match band {
            Band::Com => com,
            Band::Nav => nav,
        }
    }

    pub(crate) const fn search_mut(&mut self, band: Band) -> &mut Search {
        let [com, nav] = &mut self.session.searches;
        match band {
            Band::Com => com,
            Band::Nav => nav,
        }
    }

    /// The list that is open in the search, once it is known.
    pub(crate) fn list(&self, band: Band) -> Option<impl Iterator<Item = Item>> {
        let search = self.search(band);
        let is_own_list = |category| search.station.is_none() && search.category == category;
        let is_recent = is_own_list(Category::Recent);
        let is_own = is_own_list(Category::Own);
        // The guide has the list for navigation too, but says nothing of a way to put anything
        // into it (190-02766-02, "Create COM User Frequencies").
        let is_for_speech = band == Band::Com;
        let query = self.query();
        let answer = self.inputs.answer.as_ref();
        let answer = answer.filter(|answer| Some(answer.query) == query);
        if answer.is_none() && !is_recent && !is_own {
            return None;
        }
        let com = self.memory.com.recent.iter().map(|named| {
            let Named { channel, label } = named;
            Item::Channel(Frequency::Com(channel), label)
        });
        let nav = self.memory.nav.recent.iter().map(|named| {
            let Named { channel, label } = named;
            Item::Channel(Frequency::Nav(channel), label)
        });
        let com = com.filter(move |_| is_recent && band == Band::Com);
        let nav = nav.filter(move |_| is_recent && band == Band::Nav);
        let list = &self.memory.com.own;
        let own = list.iter().map(Item::Own);
        let new = (list.count() < OWNED).then_some(Item::New);
        let own = own.chain(new).filter(move |_| is_own && is_for_speech);
        let entries = answer.into_iter().flat_map(|answer| answer.entries);
        Some(
            com.chain(nav)
                .chain(own)
                .chain(entries.flatten().map(Item::Entry)),
        )
    }

    /// What stands in the window, with its place in the list and how long that is. A list that
    /// has become shorter shows its last entry.
    pub(crate) fn found(&self, band: Band) -> Option<(Item, [usize; 2])> {
        let count = self.list(band)?.count();
        let place = self.search(band).place().min(count.checked_sub(1)?);
        let item = self.list(band)?.nth(place)?;
        Some((item, [place.saturating_add(1), count]))
    }

    /// Either part of the double knob goes by `clicks` in the search.
    pub(crate) fn turn_search(
        &mut self,
        band: Band,
        clicks: i32,
        is_outer: bool,
    ) -> Result<(), Refused> {
        if self.search(band).editor.is_some() {
            return self.turn_editor(clicks, is_outer);
        }
        let count = self.list(band).map_or(0, Iterator::count);
        let categories = Category::all(band, self.setup.hears_position);
        let lacks_database = self.inputs.lacks_database;
        let search = self.search_mut(band);
        if let Some(typing) = &mut search.typing {
            if is_outer {
                typing.cursor = moved(typing.cursor, clicks, IDENT_SIGNS);
            } else if let Some(sign) = search.ident.get_mut(typing.cursor) {
                *sign = turned(*sign, clicks);
            }
        } else if let Some((_, place)) = &mut search.station {
            *place = moved((*place).min(count), clicks, count);
        } else if is_outer {
            let at = categories.iter().position(|one| *one == search.category);
            let to = categories.get(moved(at.unwrap_or(0), clicks, categories.len()));
            if let Some(to) = to.filter(|to| **to != search.category) {
                (search.category, search.place) = (*to, 0);
            }
        } else if search.category == Category::Database {
            if lacks_database {
                return Err(Refused::KeyInhibited);
            }
            search.type_from(0);
        } else {
            search.place = moved(search.place.min(count), clicks, count);
        }
        Ok(())
    }

    /// The push of the double knob in the search.
    pub(crate) fn push_search(&mut self, band: Band) -> Result<(), Refused> {
        let search = self.search(band);
        if search.editor.is_some() {
            return self.push_editor();
        }
        if search.station.is_none() && search.category == Category::Database {
            return self.push_ident(band);
        }
        let (item, _) = self.found(band).ok_or(Refused::KeyInhibited)?;
        match item {
            Item::Channel(frequency, label) => self.load(frequency, label),
            Item::Own(own) => self.load(Frequency::Com(own.channel), own.name.widened()),
            Item::New => {
                self.edit(None);
                Ok(())
            }
            Item::Entry(entry) => match entry.offer {
                Offer::One(frequency) => {
                    self.load(frequency, label(entry.station, entry.service, false))
                }
                Offer::Several => {
                    self.search_mut(band).station = Some((entry.station, 0));
                    Ok(())
                }
            },
        }
    }

    /// A push on the name to look up opens the frequencies of that station. While there is no
    /// name yet it begins to be entered; that is assumed.
    fn push_ident(&mut self, band: Band) -> Result<(), Refused> {
        if self.inputs.lacks_database {
            return Err(Refused::KeyInhibited);
        }
        let search = self.search_mut(band);
        match (named(search.ident), search.typing) {
            (Some(station), _) => {
                search.typing = None;
                search.station = Some((station, 0));
            }
            (None, Some(_)) => return Err(Refused::KeyInhibited),
            (None, None) => search.type_from(0),
        }
        Ok(())
    }

    /// `frequency` goes into the standby of its radio, which then has the knob, and the search
    /// is closed. That it closes by itself is assumed.
    fn load(&mut self, frequency: Frequency, label: Text<LABEL>) -> Result<(), Refused> {
        let focus = match frequency {
            Frequency::Com(channel) => {
                self.com_works()?;
                if !self.memory.com.settings.spacing.has(channel) {
                    return Err(Refused::FrequencyOutOfRange);
                }
                self.memory.com.channels.standby = channel;
                self.session.loaded.com = Some(Named { channel, label });
                Focus::Com
            }
            Frequency::Nav(channel) => {
                self.nav_works()?;
                self.memory.nav.channels.standby = channel;
                self.session.loaded.nav = Some(Named { channel, label });
                self.settle_monitoring();
                Focus::Nav
            }
        };
        self.session.go_home();
        self.session.focus = focus;
        Ok(())
    }
}
