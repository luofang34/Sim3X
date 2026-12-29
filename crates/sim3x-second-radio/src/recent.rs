//! The frequencies that were in use lately.

use serde::{Deserialize, Serialize};
use sim3x_lines::{ComChannel, NavChannel};

use crate::place::Band;
use crate::radio::SecondRadio;
use crate::text::{LABEL, Text};

/// How many of them each radio keeps (190-02766-02, "Find a COM Frequency").
pub const RECENT: usize = 20;

/// A channel with what is known of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named<T> {
    /// The channel.
    pub channel: T,
    /// The station and its service, if the channel came from the databases.
    pub label: Text<LABEL>,
}

/// The channels a radio was on, the last one first. That they are kept without power is
/// assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Recents<T>([Option<Named<T>>; RECENT]);

impl<T> Default for Recents<T> {
    fn default() -> Self {
        Self([const { None }; RECENT])
    }
}

impl<T: Copy + PartialEq> Recents<T> {
    /// It with `channel` as the last one. What is known of it is what was `loaded` with it, or
    /// what was known before.
    fn noting(self, channel: T, loaded: Option<Named<T>>) -> Self {
        let is_same = |named: &Named<T>| named.channel == channel;
        let known = loaded
            .filter(is_same)
            .or_else(|| self.iter().find(is_same))
            .unwrap_or(Named {
                channel,
                label: Text::EMPTY,
            });
        let others = self.iter().filter(|named| !is_same(named));
        let mut all = core::iter::once(known).chain(others);
        Self(core::array::from_fn(|_| all.next()))
    }

    /// They, the last one first.
    pub fn iter(&self) -> impl Iterator<Item = Named<T>> {
        self.0.into_iter().flatten()
    }
}

/// What the search has put into the standby of each radio.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Loaded {
    pub(crate) com: Option<Named<ComChannel>>,
    pub(crate) nav: Option<Named<NavChannel>>,
}

impl SecondRadio {
    /// The standby of `band` becomes the active one. That it is this which puts a channel into
    /// the list of recent ones, and not the turning of a knob, is assumed.
    pub(crate) fn activate(&mut self, band: Band) {
        let loaded = self.session.loaded;
        match band {
            Band::Com => {
                let com = &mut self.memory.com;
                com.channels.exchange();
                com.recent = com.recent.noting(com.channels.active, loaded.com);
            }
            Band::Nav => {
                let nav = &mut self.memory.nav;
                nav.channels.exchange();
                nav.recent = nav.recent.noting(nav.channels.active, loaded.nav);
            }
        }
    }
}
