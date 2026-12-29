//! What stands under a frequency: the station that has it, and what it has it for (190-02766-02,
//! "Reverse Frequency Look-up").

use sim3x_lines::{ComChannel, NavChannel};
use sim3x_tuning::Pair;

use crate::radio::SecondRadio;
use crate::recent::Named;
use crate::text::{LABEL, Text};

/// The databases are asked again after so many seconds, even if nothing else has changed (the
/// same section).
pub(crate) const ROUND_S: f64 = 60.0;

/// The channels whose stations the unit wants to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookUp {
    /// Those for speech.
    pub com: Pair<ComChannel>,
    /// Those for navigation.
    pub nav: Pair<NavChannel>,
    /// It is another one every minute: what was found for the one before is not to be used any
    /// more.
    pub round: u32,
}

/// The nearest stations on those channels, for each the active one first. A name goes with the
/// channel that it is for, so that it never stands under another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Labels {
    /// Those for speech.
    pub com: [Option<Named<ComChannel>>; 2],
    /// Those for navigation.
    pub nav: [Option<Named<NavChannel>>; 2],
}

/// The name of `channel` among `known`, the first that there is.
fn among<T: PartialEq>(
    channel: T,
    known: impl IntoIterator<Item = Named<T>>,
) -> Option<Text<LABEL>> {
    let mut known = known.into_iter();
    let named = known.find(|named| named.channel == channel && !named.label.is_empty());
    named.map(|named| named.label)
}

impl SecondRadio {
    /// What the unit wants looked up, while it knows where it is and has a database.
    pub fn looks_up(&self) -> Option<LookUp> {
        self.sees_around().then_some(LookUp {
            com: self.memory.com.channels,
            nav: self.memory.nav.channels,
            round: self.session.round,
        })
    }

    const fn sees_around(&self) -> bool {
        self.is_working() && self.inputs.has_position && !self.inputs.lacks_database
    }

    /// What stands under `channel`. Around the aircraft it is what the databases say. Without a
    /// position it is what the search has loaded there, as long as there is a database, and
    /// what is known in neither way has the name that the crew has given it ("Data Source
    /// Priority" in that section).
    pub(crate) fn com_label(&self, channel: ComChannel) -> Option<Text<LABEL>> {
        let com = &self.memory.com;
        let loaded = self.session.loaded.com.into_iter().chain(com.recent.iter());
        let found = if self.sees_around() {
            among(channel, self.inputs.labels.com.into_iter().flatten())
        } else if self.inputs.lacks_database {
            None
        } else {
            among(channel, loaded)
        };
        let own = || com.own.iter().find(|own| own.channel == channel);
        found.or_else(|| own().map(|own| own.name.widened()))
    }

    /// The same for navigation, where the crew has no names to give.
    pub(crate) fn nav_label(&self, channel: NavChannel) -> Option<Text<LABEL>> {
        let recent = self.memory.nav.recent.iter();
        if self.sees_around() {
            among(channel, self.inputs.labels.nav.into_iter().flatten())
        } else if self.inputs.lacks_database {
            None
        } else {
            among(channel, self.session.loaded.nav.into_iter().chain(recent))
        }
    }
}
