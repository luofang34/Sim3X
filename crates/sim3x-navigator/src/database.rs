//! The databases, in the unit and on the card.

use serde::{Deserialize, Serialize};

use crate::day::Day;
use crate::text::Text;

/// How many databases the unit or a card has at most.
pub const DATABASES: usize = 8;
/// Obstacles so many days after their last day are not used any more (NDB-005).
const TOO_OLD_DAYS: u32 = 180;
/// Databases, each in a place that may be empty.
pub type Databases = [Option<Database>; DATABASES];

/// What a database is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DatabaseKind {
    /// Airports, waypoints, airways and procedures.
    Navigation,
    /// The land under the map.
    Basemap,
    /// Obstacles and power lines.
    Obstacles,
    /// The taxiways of airports.
    AirportMaps,
    /// The height of the ground.
    Terrain,
    /// Charts.
    Charts,
}

impl DatabaseKind {
    /// Whether it is read from the card, and not kept in the unit (NDB-001).
    pub const fn is_on_card(self) -> bool {
        matches!(self, Self::Terrain | Self::Charts)
    }

    /// How long one of them is current, days, where that is the same for all (NDB-003).
    pub const fn cycle_days(self) -> Option<u32> {
        match self {
            Self::Navigation => Some(28),
            Self::Obstacles | Self::AirportMaps => Some(56),
            Self::Basemap | Self::Terrain | Self::Charts => None,
        }
    }
}

/// A database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Database {
    /// What it is about.
    pub kind: DatabaseKind,
    /// Its name on the screen.
    pub name: Text<12>,
    /// Its cycle.
    pub cycle: Text<8>,
    /// The first day on which it is current, if it has one.
    pub from: Option<Day>,
    /// The last day on which it is current, if it has one.
    pub until: Option<Day>,
}

impl Database {
    /// Whether it is out of date. Without a date it never is, and on a day nobody knows it is
    /// not said to be.
    pub fn is_out_of_date(&self, today: Option<Day>) -> bool {
        self.until
            .zip(today)
            .is_some_and(|(until, today)| today > until)
    }

    /// Whether it may still be used. Obstacles may not from 180 days after their last day on;
    /// everything else may (NDB-004, NDB-005).
    pub fn is_usable(&self, today: Option<Day>) -> bool {
        let days = self
            .until
            .zip(today)
            .map(|(until, today)| today.since(until));
        self.kind != DatabaseKind::Obstacles || days.is_none_or(|days| days < TOO_OLD_DAYS)
    }

    /// Whether today is known to be one of its days.
    fn is_effective(&self, today: Option<Day>) -> bool {
        today.is_some_and(|today| {
            self.from.is_none_or(|from| today >= from)
                && self.until.is_none_or(|until| today <= until)
        })
    }
}

/// The card in the slot.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Card {
    /// It cannot be read.
    Unreadable,
    /// It can.
    Readable(Databases),
}

impl Card {
    const fn databases(self) -> Databases {
        match self {
            Self::Unreadable => [None; DATABASES],
            Self::Readable(databases) => databases,
        }
    }
}

/// What the unit can use: what it has in itself, and terrain and charts from the card
/// (NDB-002).
pub(crate) fn in_use(kept: &Databases, card: Option<Card>) -> Databases {
    let own = kept.iter().flatten().filter(|d| !d.kind.is_on_card());
    let on_card = card.map(Card::databases).unwrap_or([None; DATABASES]);
    let read = on_card.iter().flatten().filter(|d| d.kind.is_on_card());
    filled(own.chain(read))
}

/// What the card has to bring the unit up to date: only what is effective today and not in it
/// yet, or `all` of it (NPW-013, NPW-014).
pub(crate) fn updates(
    kept: &Databases,
    card: Option<Card>,
    today: Option<Day>,
    all: bool,
) -> Databases {
    let on_card = card.map(Card::databases).unwrap_or([None; DATABASES]);
    let offered = on_card
        .iter()
        .flatten()
        .filter(|d| !d.kind.is_on_card())
        .filter(|d| all || (d.is_effective(today) && !is_kept(kept, d)));
    filled(offered)
}

/// What is on the card and not in use (NSY-004).
pub(crate) fn waiting(kept: &Databases, card: Option<Card>) -> Databases {
    let on_card = card.map(Card::databases).unwrap_or([None; DATABASES]);
    filled(
        on_card
            .iter()
            .flatten()
            .filter(|d| !d.kind.is_on_card() && !is_kept(kept, d)),
    )
}

/// Puts `new` in the place of what was there of its kind.
pub(crate) fn install(kept: &mut Databases, new: Database) {
    let same = kept
        .iter()
        .position(|place| place.is_some_and(|d| d.kind == new.kind));
    let free = kept.iter().position(Option::is_none);
    if let Some(place) = same.or(free).and_then(|place| kept.get_mut(place)) {
        *place = Some(new);
    }
}

fn is_kept(kept: &Databases, new: &Database) -> bool {
    kept.iter()
        .flatten()
        .any(|d| d.kind == new.kind && d.cycle == new.cycle)
}

fn filled<'a>(databases: impl Iterator<Item = &'a Database>) -> Databases {
    let mut places = [None; DATABASES];
    for (place, database) in places.iter_mut().zip(databases) {
        *place = Some(*database);
    }
    places
}
