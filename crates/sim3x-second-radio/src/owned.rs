//! The frequencies that the crew has made a list of.

use serde::{Deserialize, Serialize};
use sim3x_lines::ComChannel;

use crate::text::Text;

/// How many of them there can be, and how many signs a name of one has (190-02766-02, "Create
/// COM User Frequencies").
pub const OWNED: usize = 20;
/// See [`OWNED`].
pub const NAME_SIGNS: usize = 10;

/// A frequency with the name that the crew has given it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Own {
    /// The channel.
    pub channel: ComChannel,
    /// The name.
    pub name: Text<NAME_SIGNS>,
}

/// The list, in the order in which it was made; that order is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Owned([Option<Own>; OWNED]);

impl Owned {
    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = Own> {
        self.0.into_iter().flatten()
    }

    pub(crate) fn count(&self) -> usize {
        self.iter().count()
    }

    /// `own` takes the place of the one at `place`, or joins them behind the last. The name has
    /// to be there and to be the only one of its kind.
    pub(crate) fn takes(&self, place: Option<usize>, own: &Own) -> bool {
        let mut others = self.iter().enumerate();
        !own.name.is_empty()
            && (place.is_some() || self.count() < OWNED)
            && !others.any(|(nth, other)| Some(nth) != place && other.name == own.name)
    }

    /// Puts it there.
    pub(crate) fn put(&mut self, place: Option<usize>, own: Own) {
        let place = place.unwrap_or_else(|| self.count());
        if let Some(there) = self.0.get_mut(place) {
            *there = Some(own);
        }
    }

    /// Takes the one at `place` out; those behind it move up.
    pub(crate) fn remove(&mut self, place: usize) {
        let before = *self;
        let kept = before.iter().enumerate().filter(|(nth, _)| *nth != place);
        let mut kept = kept.map(|(_, own)| own);
        self.0 = core::array::from_fn(|_| kept.next());
    }
}
