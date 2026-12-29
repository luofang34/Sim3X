//! What the unit has in hand while it is on, and loses with its power.

use sim3x_tuning::{Decoder, TalkKey};

use crate::elapsed::Lasting;
use crate::keys::Keys;
use crate::lookup::ROUND_S;
use crate::messages::Inbox;
use crate::place::{Focus, Page, Pages};
use crate::recent::Loaded;
use crate::search::Search;
use crate::timer::Timer;
use crate::times::{BLINK_S, CAMERA_S, NAV_IN_USE_S, TURNED_S, VOLUME_S};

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
    pub(crate) timer: Timer,
    /// The messages to the crew.
    pub(crate) inbox: Inbox,
    /// How long ago the databases were asked for the stations on the channels, seconds, and
    /// how often that was so.
    pub(crate) round_s: f64,
    /// See there.
    pub(crate) round: u32,
    /// How far the blinking of what is new has gone, seconds.
    pub(crate) blink_s: f64,
    /// The sign of a picture that was written.
    pub(crate) camera: Lasting,
}

impl Session {
    /// `step_s` go by, with the talk keys as they are held now. `is_course`: what can be shown
    /// in the place of the standby is the needle of the course.
    pub(crate) fn pass(&mut self, talk: [bool; 2], is_course: bool, step_s: f64) {
        for (key, is_down) in self.talk.iter_mut().zip(talk) {
            key.follow(is_down, step_s);
        }
        self.com_turned.pass(step_s, TURNED_S);
        self.nav_turned.pass(step_s, TURNED_S);
        self.volume_turned.pass(step_s, VOLUME_S);
        self.camera.pass(step_s, CAMERA_S);
        self.idle_s += step_s;
        self.blink_s = (self.blink_s + step_s) % BLINK_S;
        self.round_s += step_s;
        if self.round_s >= ROUND_S {
            self.round_s = 0.0;
            self.round = self.round.wrapping_add(1);
        }
        // While a page is open the knob is that page's. The course gives it back too
        // (190-02766-02, "Specify an OBS Course"); that the volume does is assumed. Of the
        // timer the guide does not say so.
        let gives_back = match self.focus {
            Focus::Com => false,
            Focus::Function => is_course,
            Focus::Nav | Focus::NavVolume => true,
        };
        if gives_back && self.pages.top() == Page::Home && self.idle_s >= NAV_IN_USE_S {
            self.focus = Focus::Com;
        }
    }

    /// Back to the frequencies, with the knob where it is at first. From a page it goes back to
    /// what is shown in the place of the standby, if it was there: that may just have been
    /// chosen on that page. Both are assumed.
    pub(crate) fn go_home(&mut self) {
        if self.pages.top() == Page::Home || self.focus != Focus::Function {
            self.focus = Focus::Com;
        }
        self.pages = Pages::default();
        self.searches.iter_mut().for_each(Search::cancel);
    }
}
