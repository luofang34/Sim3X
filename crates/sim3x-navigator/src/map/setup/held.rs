//! What a line of the page 'Map Setup' holds, and the list from which it is chosen.

use crate::map::MapRange;

use super::{
    AirspacesBelow, Constraints, FuelReserve, MapAmount, Orientation, TrackVector, TrafficMode,
};

/// Ranges from which the crew chooses, 'Off' before them, with their words.
pub(crate) struct Ranges {
    pub(crate) all: &'static [Option<MapRange>],
    pub(crate) words: &'static [&'static str],
}

/// Writes such a list: `NAME: Nm1, Nm2p5`.
macro_rules! ranges {
    ($name:ident: $($range:ident),+) => {
        const $name: Ranges = Ranges {
            all: &[None, $(Some(crate::map::MapRange::$range)),+],
            words: &["Off", $(crate::map::MapRange::$range.as_str()),+],
        };
    };
}

pub(crate) use ranges;

/// From 2.5 to 25 nautical miles, of which one always holds.
const AIRWAYS: &[MapRange] = &[
    MapRange::Nm2p5,
    MapRange::Nm4,
    MapRange::Nm5,
    MapRange::Nm7p5,
    MapRange::Nm10,
    MapRange::Nm15,
    MapRange::Nm25,
];
const AIRWAY_WORDS: &[&str] = &[
    MapRange::Nm2p5.as_str(),
    MapRange::Nm4.as_str(),
    MapRange::Nm5.as_str(),
    MapRange::Nm7p5.as_str(),
    MapRange::Nm10.as_str(),
    MapRange::Nm15.as_str(),
    MapRange::Nm25.as_str(),
];

/// The place of a setting, with what can stand there.
pub(crate) enum Held<'a> {
    Range(&'a mut Option<MapRange>, &'static Ranges),
    Any(&'a mut MapRange),
    Airways(&'a mut MapRange),
    Switch(&'a mut bool),
    Orientation(&'a mut Orientation),
    Vector(&'a mut TrackVector),
    Constraints(&'a mut Constraints),
    Reserve(&'a mut FuelReserve),
    Amount(&'a mut MapAmount),
    Below(&'a mut AirspacesBelow),
    TrafficMode(&'a mut TrafficMode),
}

impl Held<'_> {
    /// The words of the list.
    pub(crate) const fn words(&self) -> &'static [&'static str] {
        match self {
            Self::Range(_, ranges) => ranges.words,
            Self::Any(_) => MapRange::WORDS,
            Self::Airways(_) => AIRWAY_WORDS,
            Self::Switch(_) => &["Off", "On"],
            Self::Orientation(_) => Orientation::WORDS,
            Self::Vector(_) => TrackVector::WORDS,
            Self::Constraints(_) => Constraints::WORDS,
            Self::Reserve(_) => FuelReserve::WORDS,
            Self::Amount(_) => MapAmount::WORDS,
            Self::Below(_) => AirspacesBelow::WORDS,
            Self::TrafficMode(_) => TrafficMode::WORDS,
        }
    }

    /// The place in the list of what holds.
    pub(crate) fn place(&self) -> Option<usize> {
        fn place<T: PartialEq>(all: &[T], held: &T) -> Option<usize> {
            all.iter().position(|one| one == held)
        }
        match self {
            Self::Range(held, ranges) => place(ranges.all, held),
            Self::Any(held) => place(MapRange::ALL, held),
            Self::Airways(held) => place(AIRWAYS, held),
            Self::Switch(held) => Some(usize::from(**held)),
            Self::Orientation(held) => place(Orientation::ALL, held),
            Self::Vector(held) => place(TrackVector::ALL, held),
            Self::Constraints(held) => place(Constraints::ALL, held),
            Self::Reserve(held) => place(FuelReserve::ALL, held),
            Self::Amount(held) => place(MapAmount::ALL, held),
            Self::Below(held) => place(AirspacesBelow::ALL, held),
            Self::TrafficMode(held) => place(TrafficMode::ALL, held),
        }
    }

    /// Puts the `place`-th value of the list there. Whether there is one.
    pub(crate) fn put(self, place: usize) -> bool {
        fn set<T: Copy>(held: &mut T, all: &[T], place: usize) -> bool {
            let chosen = all.get(place);
            if let Some(chosen) = chosen {
                *held = *chosen;
            }
            chosen.is_some()
        }
        match self {
            Self::Range(held, ranges) => set(held, ranges.all, place),
            Self::Any(held) => set(held, MapRange::ALL, place),
            Self::Airways(held) => set(held, AIRWAYS, place),
            Self::Switch(held) => set(held, &[false, true], place),
            Self::Orientation(held) => set(held, Orientation::ALL, place),
            Self::Vector(held) => set(held, TrackVector::ALL, place),
            Self::Constraints(held) => set(held, Constraints::ALL, place),
            Self::Reserve(held) => set(held, FuelReserve::ALL, place),
            Self::Amount(held) => set(held, MapAmount::ALL, place),
            Self::Below(held) => set(held, AirspacesBelow::ALL, place),
            Self::TrafficMode(held) => set(held, TrafficMode::ALL, place),
        }
    }
}
