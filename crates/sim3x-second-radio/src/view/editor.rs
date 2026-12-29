//! The pages for a frequency of the crew on the screen.

use sim3x_lines::ComChannel;

use crate::editor::{Asks, Field, Removal};
use crate::owned::NAME_SIGNS;
use crate::radio::SecondRadio;

/// The page on which a frequency of the crew is made or changed, or a question about it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EditorView {
    /// The form.
    Form {
        /// What the crew does with it.
        title: &'static str,
        /// The channel.
        channel: ComChannel,
        /// The name, with a blank where there is no sign.
        name: [char; NAME_SIGNS],
        /// The sign of the name that is being changed.
        cursor: Option<usize>,
        /// Its fields and buttons, from above.
        fields: &'static [Field],
        /// The one that the knob works on.
        marked: Field,
        /// It has a name of its own, so it can be kept.
        is_ready: bool,
    },
    /// The question whether to take this one out.
    RemoveOne {
        /// The channel.
        channel: ComChannel,
        /// The button that a push works.
        marked: Removal,
    },
    /// The question whether to take all of them out.
    RemoveAll {
        /// A push does it. Otherwise it leaves them.
        removes: bool,
    },
}

impl SecondRadio {
    pub(super) fn editor_view(&self) -> Option<EditorView> {
        let editor = self.editor()?;
        Some(match editor.asks {
            Some(Asks::One(marked)) => EditorView::RemoveOne {
                channel: editor.channel,
                marked,
            },
            Some(Asks::All(removes)) => EditorView::RemoveAll { removes },
            None => EditorView::Form {
                title: if editor.place.is_some() {
                    "Edit User Frequency"
                } else {
                    "Add User Frequency"
                },
                channel: editor.channel,
                name: editor.name.map(char::from),
                cursor: editor.typing.map(|(cursor, _)| cursor),
                fields: editor.fields(),
                marked: editor.field,
                is_ready: editor.is_ready(&self.memory.com.own),
            },
        })
    }
}
