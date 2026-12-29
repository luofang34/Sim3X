//! The pages on which the crew makes, changes and takes out a frequency of its own
//! (190-02766-02, "Create COM User Frequencies" and the two sections behind it).
//!
//! The outer part of the knob goes through the fields and the inner one changes what stands in
//! one; a push works a button. That the name is opened by a push, and is entered like the one
//! that is looked up, is assumed.

use sim3x_lines::{ComChannel, Refused};
use sim3x_tuning::{com_by_channel, com_by_megahertz};

use crate::owned::{NAME_SIGNS, Own, Owned};
use crate::place::{Band, moved};
use crate::radio::SecondRadio;
use crate::search::{Item, turned};
use crate::settings::Spacing;
use crate::text::Text;

/// A field or a button of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The figures before the point.
    Megahertz,
    /// Those behind it.
    Kilohertz,
    /// The name.
    Name,
    /// The button that keeps it.
    Save,
    /// The button that takes it out, for one that is in the list.
    Delete,
}

/// A button of the question whether to take one out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// It stays.
    Cancel,
    /// It goes.
    Delete,
    /// All of them are to go, which is asked once more.
    All,
}

const FIELDS: [Field; 5] = [
    Field::Megahertz,
    Field::Kilohertz,
    Field::Name,
    Field::Save,
    Field::Delete,
];
const REMOVALS: [Removal; 3] = [Removal::Cancel, Removal::Delete, Removal::All];

/// A frequency while the crew works on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Editor {
    /// Its place in the list, unless it is new.
    pub(crate) place: Option<usize>,
    pub(crate) channel: ComChannel,
    /// The name, with a blank where there is no sign.
    pub(crate) name: [u8; NAME_SIGNS],
    pub(crate) field: Field,
    /// The name is being entered: the place that the knob changes, and the name before.
    pub(crate) typing: Option<(usize, [u8; NAME_SIGNS])>,
    /// The question that lies over the form.
    pub(crate) asks: Option<Asks>,
}

/// A question before something is taken out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asks {
    /// Whether to take this one out, with the marked button.
    One(Removal),
    /// Whether to take all of them out. The mark is on the button that does.
    All(bool),
}

impl Editor {
    /// One for a new frequency. That it begins with the channel of the standby is assumed.
    pub(crate) const fn new(channel: ComChannel) -> Self {
        Self {
            place: None,
            channel,
            name: [b' '; NAME_SIGNS],
            field: Field::Megahertz,
            typing: None,
            asks: None,
        }
    }

    /// One for `own` at `place` of the list.
    pub(crate) fn of(place: usize, own: Own) -> Self {
        let mut name = [b' '; NAME_SIGNS];
        for (to, sign) in name.iter_mut().zip(own.name.as_str().bytes()) {
            *to = sign;
        }
        Self {
            place: Some(place),
            name,
            ..Self::new(own.channel)
        }
    }

    pub(crate) const fn fields(&self) -> &'static [Field] {
        match (self.place, FIELDS.split_last()) {
            (None, Some((_, new))) => new,
            _ => &FIELDS,
        }
    }

    /// What would be kept.
    pub(crate) fn own(&self) -> Own {
        Own {
            channel: self.channel,
            name: Text::trimmed(&self.name),
        }
    }

    /// Whether it can be kept in `list`.
    pub(crate) fn is_ready(&self, list: &Owned) -> bool {
        list.takes(self.place, &self.own())
    }

    /// Goes back by one step on these pages. Whether there was one.
    pub(crate) const fn back(&mut self) -> bool {
        if let Some((_, before)) = self.typing {
            self.name = before;
            self.typing = None;
        } else if self.asks.is_some() {
            self.asks = None;
        } else {
            return false;
        }
        true
    }

    fn turn(&mut self, clicks: i32, is_outer: bool, spacing: Spacing) -> Result<(), Refused> {
        if let Some(asks) = &mut self.asks {
            asks.turn(clicks);
        } else if let Some((cursor, _)) = &mut self.typing {
            if is_outer {
                *cursor = moved(*cursor, clicks, NAME_SIGNS);
            } else if let Some(sign) = self.name.get_mut(*cursor) {
                *sign = turned(*sign, clicks);
            }
        } else if is_outer {
            let fields = self.fields();
            let at = fields.iter().position(|field| *field == self.field);
            let to = moved(at.unwrap_or(0), clicks, fields.len());
            self.field = fields.get(to).copied().unwrap_or(self.field);
        } else {
            self.channel = match self.field {
                Field::Megahertz => com_by_megahertz(self.channel, clicks),
                Field::Kilohertz => com_by_channel(self.channel, clicks, spacing.told()),
                Field::Name | Field::Save | Field::Delete => return Err(Refused::KeyInhibited),
            };
        }
        Ok(())
    }
}

impl Asks {
    /// Either part of the knob goes through the buttons; that is assumed.
    fn turn(&mut self, clicks: i32) {
        match self {
            Self::One(marked) => {
                let at = REMOVALS.iter().position(|one| one == marked);
                let to = moved(at.unwrap_or(0), clicks, REMOVALS.len());
                *marked = REMOVALS.get(to).copied().unwrap_or(*marked);
            }
            // The button that takes them out stands at the left.
            Self::All(removes) if clicks != 0 => *removes = clicks < 0,
            Self::All(_) => {}
        }
    }
}

impl SecondRadio {
    /// The form for a frequency of the crew, while it is open. Only the radio for speech has
    /// such a list.
    pub(crate) const fn editor(&self) -> Option<&Editor> {
        self.search(Band::Com).editor.as_ref()
    }

    /// Opens the form for the frequency at `place` of the list, or for a new one.
    pub(crate) fn edit(&mut self, place: Option<usize>) {
        let own = place.and_then(|place| {
            let own = self.memory.com.own.iter().nth(place)?;
            Some(Editor::of(place, own))
        });
        let new = Editor::new(self.memory.com.channels.standby);
        self.search_mut(Band::Com).editor = Some(own.unwrap_or(new));
    }

    /// The place in the list of the crew of the frequency that stands in the window.
    pub(crate) fn own_place(&self, band: Band) -> Option<usize> {
        match self.found(band)? {
            (Item::Own(_), [place, _]) => place.checked_sub(1),
            _ => None,
        }
    }

    pub(crate) fn turn_editor(&mut self, clicks: i32, is_outer: bool) -> Result<(), Refused> {
        let spacing = self.memory.com.settings.spacing;
        let editor = &mut self.search_mut(Band::Com).editor;
        let editor = editor.as_mut().ok_or(Refused::KeyInhibited)?;
        editor.turn(clicks, is_outer, spacing)
    }

    /// The push of the double knob on these pages.
    pub(crate) fn push_editor(&mut self) -> Result<(), Refused> {
        let mut editor = *self.editor().ok_or(Refused::KeyInhibited)?;
        let list = &mut self.memory.com.own;
        match (editor.asks, editor.field, editor.place) {
            (Some(Asks::One(Removal::Cancel)), ..) => editor.asks = None,
            (Some(Asks::One(Removal::All)), ..) => editor.asks = Some(Asks::All(false)),
            (Some(Asks::All(false)), _, Some(_)) => {
                editor.asks = Some(Asks::One(Removal::Cancel));
            }
            (Some(Asks::One(Removal::Delete)), _, Some(place)) => {
                list.remove(place);
                return self.leave_editor();
            }
            (Some(Asks::All(true)), ..) => {
                *list = Owned::default();
                return self.leave_editor();
            }
            (None, Field::Name, _) => {
                editor.typing = match editor.typing {
                    Some(_) => None,
                    None => Some((0, editor.name)),
                };
            }
            (None, Field::Save, place) if editor.is_ready(list) => {
                list.put(place, editor.own());
                return self.leave_editor();
            }
            (None, Field::Delete, Some(_)) => editor.asks = Some(Asks::One(Removal::Delete)),
            _ => return Err(Refused::KeyInhibited),
        }
        self.search_mut(Band::Com).editor = Some(editor);
        Ok(())
    }

    /// Back to the list, whose window stands on the frequency that was worked on.
    fn leave_editor(&mut self) -> Result<(), Refused> {
        let last = self.memory.com.own.count().saturating_sub(1);
        let search = self.search_mut(Band::Com);
        let place = search.editor.take().map(|editor| editor.place);
        search.place = place.flatten().unwrap_or(last).min(last);
        Ok(())
    }
}
