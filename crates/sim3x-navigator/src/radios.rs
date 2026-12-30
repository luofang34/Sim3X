//! What is kept of the radios, and how they are tuned.

pub(crate) mod channels;
pub(crate) mod dial;
pub(crate) mod tuner;

use serde::{Deserialize, Serialize};
use sim3x_lines::{ComChannel, NavChannel, Volume};

use sim3x_tuning::Pair;

use crate::frequency::{Frequency, Side};
use crate::name::NAME_PLACES;
use crate::text::Text;

/// How many frequencies each list of recent ones holds. Assumed (NTN-027).
pub const RECENT: usize = 20;
/// How many own frequencies the crew can store for each radio (NTN-038). That each radio has a
/// list of its own is assumed.
pub const OWN: usize = 15;

/// A frequency that the crew has named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnFrequency {
    /// Its name.
    pub name: Text<NAME_PLACES>,
    /// It.
    pub frequency: Frequency,
}

/// The lists of a radio.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lists {
    /// Those that were tuned lately, the last one first.
    pub recent: [Option<Frequency>; RECENT],
    /// Those of the crew, without a gap before the last.
    pub own: [Option<OwnFrequency>; OWN],
}

impl Lists {
    const EMPTY: Self = Self {
        recent: [None; RECENT],
        own: [None; OWN],
    };

    fn note(&mut self, frequency: Frequency) {
        let before = self.recent;
        let others = before.into_iter().flatten().filter(|old| *old != frequency);
        let mut all = core::iter::once(frequency).chain(others);
        self.recent = core::array::from_fn(|_| all.next());
    }

    /// Takes the own frequency at `place` out, and closes the gap.
    pub(crate) fn forget(&mut self, place: usize) {
        let mut left = self.own;
        if let Some(gone) = left.get_mut(place) {
            *gone = None;
        }
        let mut left = left.into_iter().flatten();
        self.own = core::array::from_fn(|_| left.next());
    }
}

/// What is kept of one radio (NPW-030, NPW-031).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Kept<T> {
    /// Its channels.
    pub channels: Pair<T>,
    /// Its volume.
    pub volume: Volume,
    /// Its lists. That they are kept is assumed.
    pub lists: Lists,
}

impl<T> Kept<T> {
    const fn new(channels: Pair<T>, volume: Volume) -> Self {
        Self {
            channels,
            volume,
            lists: Lists::EMPTY,
        }
    }
}

/// What is kept of both radios.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Radios {
    /// The radio for speech.
    pub com: Kept<ComChannel>,
    /// The receiver for navigation.
    pub nav: Kept<NavChannel>,
}

impl Radios {
    /// Radios on these channels, with empty lists.
    pub const fn new(
        com: Pair<ComChannel>,
        nav: Pair<NavChannel>,
        com_volume: Volume,
        nav_volume: Volume,
    ) -> Self {
        Self {
            com: Kept::new(com, com_volume),
            nav: Kept::new(nav, nav_volume),
        }
    }

    /// The channels of `side`.
    pub fn channels(&self, side: Side) -> Pair<Frequency> {
        match side {
            Side::Com => Pair {
                active: Frequency::Com(self.com.channels.active),
                standby: Frequency::Com(self.com.channels.standby),
            },
            Side::Nav => Pair {
                active: Frequency::Nav(self.nav.channels.active),
                standby: Frequency::Nav(self.nav.channels.standby),
            },
        }
    }

    /// The lists of `side`.
    pub const fn lists(&self, side: Side) -> &Lists {
        match side {
            Side::Com => &self.com.lists,
            Side::Nav => &self.nav.lists,
        }
    }

    pub(crate) const fn lists_mut(&mut self, side: Side) -> &mut Lists {
        match side {
            Side::Com => &mut self.com.lists,
            Side::Nav => &mut self.nav.lists,
        }
    }

    pub(crate) const fn volume_mut(&mut self, side: Side) -> &mut Volume {
        match side {
            Side::Com => &mut self.com.volume,
            Side::Nav => &mut self.nav.volume,
        }
    }

    pub(crate) const fn set_standby(&mut self, frequency: Frequency) {
        match frequency {
            Frequency::Com(channel) => self.com.channels.standby = channel,
            Frequency::Nav(channel) => self.nav.channels.standby = channel,
        }
    }

    /// `frequency` becomes the active one. That it is this which puts it into the list of
    /// recent ones is assumed (NTN-026).
    pub(crate) fn activate(&mut self, frequency: Frequency) {
        self.set_standby(frequency);
        match frequency {
            Frequency::Com(_) => self.com.channels.exchange(),
            Frequency::Nav(_) => self.nav.channels.exchange(),
        }
        self.lists_mut(frequency.side()).note(frequency);
    }
}
