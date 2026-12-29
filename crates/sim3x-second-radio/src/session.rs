//! What the unit has in hand while it is on, and loses with its power.

use sim3x_tuning::{Decoder, TalkKey};

use crate::elapsed::Lasting;
use crate::keys::Keys;
use crate::place::{Focus, Page, Pages};
use crate::recent::Loaded;
use crate::search::Search;
use crate::times::{CAMERA_S, NAV_IN_USE_S, TURNED_S, VOLUME_S};

/// Everything that begins anew when the unit comes on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Session {
    pub(crate) keys: Keys,
    pub(crate) focus: Focus,
    pub(crate) pages: Pages,
    /// The search for each radio, that for speech first.
    pub(crate) searches: [Search; 2],
    pub(crate) loaded: Loaded,
    /// The time since anything was touched, seconds.
    pub(crate) idle_s: f64,
    /// The automatic squelch of the radio for speech is off.
    pub(crate) squelch_open: bool,
    /// Its standby is listened to as well.
    pub(crate) com_monitoring: bool,
    /// Its talk keys.
    pub(crate) talk: [TalkKey; 2],
    /// Its standby was turned lately.
    pub(crate) com_turned: Lasting,
    /// Its volume was turned lately.
    pub(crate) volume_turned: Lasting,
    /// The Morse code of the active station is heard. That this is off after a start is
    /// assumed.
    pub(crate) ident_on: bool,
    /// The standby for navigation is listened to. Off after a start, as for speech.
    pub(crate) nav_monitoring: bool,
    /// The standby for navigation was turned lately.
    pub(crate) nav_turned: Lasting,
    /// The Morse code of the active station.
    pub(crate) decoder: Decoder,
    /// The sign of a picture that was written.
    pub(crate) camera: Lasting,
}

impl Session {
    /// `step_s` go by, with the talk keys as they are held now.
    pub(crate) fn pass(&mut self, talk: [bool; 2], step_s: f64) {
        for (key, is_down) in self.talk.iter_mut().zip(talk) {
            key.follow(is_down, step_s);
        }
        self.com_turned.pass(step_s, TURNED_S);
        self.nav_turned.pass(step_s, TURNED_S);
        self.volume_turned.pass(step_s, VOLUME_S);
        self.camera.pass(step_s, CAMERA_S);
        self.idle_s += step_s;
        let is_nav = matches!(self.focus, Focus::Nav | Focus::NavVolume);
        // While a page is open the knob is that page's. That the volume gives it back as the
        // standby does is assumed.
        if is_nav && self.pages.top() == Page::Home && self.idle_s >= NAV_IN_USE_S {
            self.focus = Focus::Com;
        }
    }

    /// Back to the frequencies, with the knob where it is at first. The latter is assumed.
    pub(crate) fn go_home(&mut self) {
        self.pages = Pages::default();
        self.focus = Focus::Com;
        self.searches.iter_mut().for_each(Search::cancel);
    }
}
