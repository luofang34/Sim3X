//! The bar at the foot, which names what the knobs do.

use crate::action::Key;
use crate::editor::{Editor, Field};
use crate::memory::Function;
use crate::place::{Band, Focus, Page};
use crate::radio::SecondRadio;
use crate::settings::ComItem;

/// The bar at the foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    /// What the small knob does, at the left. The knob does so on every page, but the bar has
    /// no room for it beside an open page or the words of the timer.
    pub small: Option<Words>,
    /// What the double knob does, at the right.
    pub double: Option<Words>,
    /// Which of three functions has the knob, for the bars that mark it (RKN-031). With two
    /// functions there are no such bars.
    pub locator: Option<Focus>,
    /// The sign that a picture was written.
    pub has_camera: bool,
}

/// What stands there for one knob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Words {
    /// What it does when it is turned and when it is pushed, beside the signs for both.
    Does {
        /// When it is turned.
        turn: Turn,
        /// When it is pushed.
        push: Option<&'static str>,
    },
    /// The knob is pushed: what it does when it is held.
    Hold(&'static str),
}

/// What turning a knob does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// The knob, or both parts of it together.
    Whole(&'static str),
    /// Either part of the double knob something else.
    Each {
        /// The outer one.
        outer: &'static str,
        /// The inner one.
        inner: &'static str,
    },
}

const fn whole(turn: &'static str, push: Option<&'static str>) -> Words {
    Words::Does {
        turn: Turn::Whole(turn),
        push,
    }
}

const fn each(outer: &'static str, inner: &'static str, push: Option<&'static str>) -> Words {
    Words::Does {
        turn: Turn::Each { outer, inner },
        push,
    }
}

/// What the double knob does on the pages for a frequency of the crew. The guide has no words
/// for that, so they are assumed.
const fn editor_words(editor: &Editor) -> Words {
    if editor.asks.is_some() {
        return whole("Select", Some("Push ENT"));
    }
    if editor.typing.is_some() {
        return whole("Name", Some("Push ENT"));
    }
    match editor.field {
        Field::Megahertz => each("Field", "MHz", None),
        Field::Kilohertz => each("Field", "kHz", None),
        Field::Name => whole("Field", Some("Push Edit")),
        Field::Save => whole("Field", Some("Push Save")),
        Field::Delete => whole("Field", Some("Push Delete")),
    }
}

impl SecondRadio {
    pub(crate) fn bar(&self) -> Bar {
        let keys = &self.session.keys;
        let is_home = self.session.pages.top() == Page::Home;
        let has_timer =
            self.session.focus == Focus::Function && self.memory.function == Function::Timer;
        let small = if keys.waits(Key::SmallKnob) && !self.inputs.com_failed {
            Some(Words::Hold("Hold for 121.50"))
        } else {
            (is_home && !has_timer).then_some(whole("COM VOL", Some("Push SQ")))
        };
        let double = if keys.waits(Key::DoubleKnob) {
            Some(Words::Hold("Hold for Find"))
        } else {
            self.double_words()
        };
        let has_three =
            is_home && self.function_takes_knob() && self.session.focus != Focus::NavVolume;
        Bar {
            small,
            double,
            locator: has_three.then_some(self.session.focus),
            has_camera: self.session.camera.is_on(),
        }
    }

    /// What the double knob does. On a page that can only be read it does nothing.
    fn double_words(&self) -> Option<Words> {
        let page = self.session.pages.top();
        if let (Page::Search(Band::Com), Some(editor)) = (page, self.editor()) {
            return Some(editor_words(editor));
        }
        Some(match page {
            Page::Sheet { sheet, .. } => {
                sheet.changeable().next()?;
                each("Item", "Edit", None)
            }
            Page::Home => self.home_words(),
            Page::Menu { .. } => each("Tab", "Item", None),
            Page::ComSettings { place } => {
                // No figure has the words for a threshold that is set by hand (RKN-042).
                let is_automatic = self.com_item(place) == Some(ComItem::Squelch)
                    && !self.memory.com.settings.is_squelch_by_hand;
                whole("Item", is_automatic.then_some("Push Manual"))
            }
            Page::Messages => whole("Scroll", None),
            Page::Search(band) if self.search(band).typing.is_some() => {
                whole("Ident", Some("Push ENT"))
            }
            Page::Search(band) if self.search(band).station().is_some() => whole("Freq", None),
            Page::Search(_) => each("Category", "Freq", None),
        })
    }

    const fn home_words(&self) -> Words {
        match (self.session.focus, self.memory.function) {
            (Focus::Com, Function::Cdi) if self.function_takes_knob() => {
                whole("Freq", Some("Push CDI"))
            }
            (Focus::Com, Function::Timer) => whole("Freq", Some("Push TMR")),
            (Focus::Com, _) => whole("Freq", Some("Push NAV")),
            (Focus::Function, Function::Timer) if self.session.timer.setting.is_some() => {
                whole("Time", Some("Push ENT"))
            }
            (Focus::Function, Function::Timer) => each("Timer Type", "Edit", Some("Push NAV")),
            (Focus::Function, _) => each("OBS", "Adjust", Some("Push NAV")),
            (Focus::Nav, _) => whole("Freq", Some("Push COM")),
            (Focus::NavVolume, _) => whole("NAV VOL", Some("Push ID")),
        }
    }
}
