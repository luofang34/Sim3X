//! What a key, a knob or a request from the line does.

use sim3x_lines::{ComChannel, ComRequest, NavRequest, Radio, RadioRequest, Refused};
use sim3x_tuning::{Press, com_by_channel, com_by_megahertz, nav_by_channel, nav_by_megahertz};

use crate::action::{Action, Key};
use crate::navigation::is_range;
use crate::place::{Band, Focus, MenuItem, Opened, Page};
use crate::radio::SecondRadio;
use crate::settings::{ComItem, Percent, fitted};
use crate::times::HOLD_S;
use crate::view::SoftKey;

/// The emergency frequency, kilohertz (RCM-026).
const EMERGENCY_KHZ: u32 = 121_500;

impl SecondRadio {
    /// Does `action`, whole or not at all.
    ///
    /// A key that has a second meaning when it is held does its first one when it is let go;
    /// that is assumed (RKN-005). The others work when they go down.
    ///
    /// # Errors
    ///
    /// [`Refused::UnitSilent`] if the unit does not work, or is not set up to hear the
    /// display; [`Refused::UnitFailed`] if the radio it is for has failed;
    /// [`Refused::KeyInhibited`] if this does nothing now; [`Refused::NoSuchRadio`] for a request to another unit; and
    /// [`Refused::FrequencyOutOfRange`] for a channel the radio is not set up for.
    pub fn act(&mut self, action: Action) -> Result<(), Refused> {
        match action {
            Action::PastStop => return self.turn_past_stop(true),
            Action::BackFromStop => return self.turn_past_stop(false),
            _ => {}
        }
        if !self.is_working() {
            return Err(Refused::UnitSilent);
        }
        if !matches!(action, Action::Ask(_)) {
            self.session.idle_s = 0.0;
        }
        let was_reading = self.session.pages.has_messages();
        let done = self.work(action);
        if was_reading && !self.session.pages.has_messages() {
            self.session.inbox.acknowledge();
        }
        done
    }

    fn work(&mut self, action: Action) -> Result<(), Refused> {
        match action {
            Action::Down(key) => self.press(key),
            Action::Up(key) => self.let_go(key),
            Action::Small(clicks) => self.turn_com_volume(clicks),
            Action::Outer(clicks) => self.turn_outer(clicks),
            Action::Inner(clicks) => self.turn_inner(clicks),
            Action::Ask(request) => self.ask(request),
            Action::PastStop | Action::BackFromStop => Ok(()),
        }
    }

    /// The stop is a switch of its own, so it can be worked without supply too.
    fn turn_past_stop(&mut self, is_past: bool) -> Result<(), Refused> {
        self.memory.is_past_stop = is_past;
        self.power = self.power.turned(is_past);
        Ok(())
    }

    /// Keys that are held do their second meaning.
    pub(crate) fn hold_keys(&mut self, step_s: f64) {
        for key in [Key::Transfer, Key::SmallKnob] {
            if self.session.keys.is_held(key, step_s, HOLD_S) && !self.inputs.com_failed {
                self.tune_emergency();
            }
        }
        if self.session.keys.is_held(Key::DoubleKnob, step_s, HOLD_S) {
            let band = self.session.focus.band();
            self.session.timer.setting = None;
            self.session.pages.open_search(band);
        }
    }

    /// The emergency frequency goes into the standby and is exchanged (RCM-027).
    fn tune_emergency(&mut self) {
        if let Ok(channel) = ComChannel::new(EMERGENCY_KHZ) {
            self.memory.com.channels.standby = channel;
            self.activate(Band::Com);
            self.session.com_turned.end();
        }
    }

    fn press(&mut self, key: Key) -> Result<(), Refused> {
        let takes_picture = key == Key::UpperSoft && self.session.keys.waits(Key::Monitor);
        let is_at_once = matches!(key, Key::UpperSoft | Key::LowerSoft | Key::Menu);
        let press = if is_at_once && !takes_picture {
            Press::Spent
        } else {
            Press::Down { for_s: 0.0 }
        };
        self.session.keys.set(key, press);
        let [upper, lower] = self.soft_keys();
        match key {
            Key::UpperSoft if !takes_picture => self.press_soft(upper),
            Key::LowerSoft => self.press_soft(lower),
            Key::Menu => {
                self.session.timer.setting = None;
                self.session.pages.open_menu();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn let_go(&mut self, key: Key) -> Result<(), Refused> {
        let did_wait = self.session.keys.waits(key);
        self.session.keys.set(key, Press::Up);
        if !did_wait {
            return Ok(());
        }
        match key {
            Key::Transfer => self.exchange(self.session.focus.band()),
            Key::SmallKnob => self.set_squelch(!self.session.squelch_open),
            Key::DoubleKnob => self.push(),
            Key::Monitor => self.press_monitor(),
            Key::UpperSoft => self.take_picture(),
            Key::LowerSoft | Key::Menu => Ok(()),
        }
    }

    /// The upper soft key was let go while the monitor key is down (RKN-036). The monitor key
    /// then does nothing by itself; that is assumed, as is that it has to be down till the end.
    fn take_picture(&mut self) -> Result<(), Refused> {
        if !self.session.keys.waits(Key::Monitor) {
            return Err(Refused::KeyInhibited);
        }
        self.session.keys.set(Key::Monitor, Press::Spent);
        if !self.inputs.has_card {
            return Err(Refused::KeyInhibited);
        }
        self.pictures = self.pictures.wrapping_add(1);
        self.session.camera.begin();
        Ok(())
    }

    fn press_soft(&mut self, key: Option<SoftKey>) -> Result<(), Refused> {
        let session = &mut self.session;
        match key {
            Some(SoftKey::FindCom) => session.pages.open_search(Band::Com),
            Some(SoftKey::FindNav) => session.pages.open_search(Band::Nav),
            Some(SoftKey::NavVolume) => session.focus = Focus::NavVolume,
            // It works for as long as it is down, like the talk keys at the yokes.
            Some(SoftKey::Talk) => {}
            Some(SoftKey::Messages) if session.pages.has_messages() => self.go_back(),
            Some(SoftKey::Messages) => session.pages.open(Opened::Messages),
            Some(SoftKey::Home) => session.go_home(),
            Some(SoftKey::Edit) => {
                let place = self.own_place(Band::Com);
                self.edit(place);
            }
            Some(SoftKey::Back) if session.pages.top() == Page::Home => session.go_home(),
            Some(SoftKey::Cancel) if session.timer.setting.is_some() => {
                session.timer.setting = None;
            }
            Some(SoftKey::Back | SoftKey::Cancel) => self.go_back(),
            Some(SoftKey::DirectCourse) => return self.go_direct(),
            Some(SoftKey::Reset) => session.timer.reset(),
            Some(SoftKey::Start | SoftKey::Stop) => session.timer.toggle(),
            None => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// Takes the uppermost page away, or the uppermost part of a search.
    const fn go_back(&mut self) {
        let is_within = match self.session.pages.searches() {
            Some(band) => self.search_mut(band).back(),
            None => false,
        };
        if !is_within {
            self.session.pages.back();
        }
    }

    fn press_monitor(&mut self) -> Result<(), Refused> {
        match self.session.focus.band() {
            Band::Com => self.set_monitoring(!self.session.com_monitoring),
            Band::Nav => {
                self.nav_works()?;
                if !is_range(self.memory.nav.channels.standby) {
                    return Err(Refused::KeyInhibited);
                }
                self.session.nav_monitoring = !self.session.nav_monitoring;
                Ok(())
            }
        }
    }

    /// The push of the double knob.
    fn push(&mut self) -> Result<(), Refused> {
        match self.session.pages.top() {
            Page::Home if self.session.focus == Focus::NavVolume => {
                self.nav_works()?;
                self.session.ident_on = !self.session.ident_on;
            }
            Page::Home if self.enter_countdown() => {}
            Page::Home => self.pass_knob_on(),
            Page::Menu { tab, place } => {
                let item = tab.items(&self.setup).get(place);
                self.select(*item.ok_or(Refused::KeyInhibited)?);
            }
            Page::ComSettings { place } => return self.push_setting(place),
            Page::Search(band) => return self.push_search(band),
            Page::Messages | Page::Sheet { .. } => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// The line at `place` of the settings for speech.
    pub(crate) fn com_item(&self, place: usize) -> Option<ComItem> {
        ComItem::all(self.setup.has_intercom).get(place).copied()
    }

    /// The threshold of the squelch is set by hand, or no longer (RCM-019). At the other lines
    /// a push does nothing.
    fn push_setting(&mut self, place: usize) -> Result<(), Refused> {
        self.com_works()?;
        if self.com_item(place) != Some(ComItem::Squelch) {
            return Err(Refused::KeyInhibited);
        }
        let settings = &mut self.memory.com.settings;
        settings.is_squelch_by_hand = !settings.is_squelch_by_hand;
        Ok(())
    }

    fn turn_setting(&mut self, place: usize, clicks: i32) -> Result<(), Refused> {
        self.com_works()?;
        let item = self.com_item(place).ok_or(Refused::KeyInhibited)?;
        let com = &mut self.memory.com;
        if !com.settings.turn(item, clicks) {
            return Err(Refused::KeyInhibited);
        }
        com.channels = fitted(com.channels, com.settings.spacing);
        Ok(())
    }

    fn select(&mut self, item: MenuItem) {
        match item {
            MenuItem::VorInfo(info) => self.memory.vor_info = info,
            MenuItem::Function(function) => self.choose(function),
            MenuItem::ComSettings => self.session.pages.open(Opened::ComSettings(0)),
            MenuItem::Messages => self.session.pages.open(Opened::Messages),
            MenuItem::Sheet(sheet) => self.session.pages.open(Opened::Sheet(sheet, 0)),
        }
    }

    fn turn_outer(&mut self, clicks: i32) -> Result<(), Refused> {
        match self.session.pages.top() {
            Page::Home => self.turn_home(clicks, true),
            Page::Menu { .. } => {
                self.session.pages.turn_tab(clicks);
                Ok(())
            }
            Page::ComSettings { .. } => {
                let count = ComItem::all(self.setup.has_intercom).len();
                self.session.pages.turn_line(clicks, count);
                Ok(())
            }
            Page::Search(band) => self.turn_search(band, clicks, true),
            Page::Sheet { sheet, place } => self.turn_sheet((sheet, place), clicks, true),
            Page::Messages => self.scroll_messages(clicks),
        }
    }

    fn turn_inner(&mut self, clicks: i32) -> Result<(), Refused> {
        match self.session.pages.top() {
            Page::Home => self.turn_home(clicks, false),
            Page::Menu { .. } => {
                self.session.pages.turn_item(clicks, &self.setup);
                Ok(())
            }
            Page::ComSettings { place } => self.turn_setting(place, clicks),
            Page::Search(band) => self.turn_search(band, clicks, false),
            Page::Sheet { sheet, place } => self.turn_sheet((sheet, place), clicks, false),
            Page::Messages => self.scroll_messages(clicks),
        }
    }

    fn scroll_messages(&mut self, clicks: i32) -> Result<(), Refused> {
        self.session.inbox.scroll(clicks);
        Ok(())
    }

    fn turn_home(&mut self, clicks: i32, is_outer: bool) -> Result<(), Refused> {
        match self.session.focus {
            Focus::Com => {
                self.com_works()?;
                let spacing = self.memory.com.settings.spacing;
                let standby = &mut self.memory.com.channels.standby;
                *standby = if is_outer {
                    com_by_megahertz(*standby, clicks)
                } else {
                    com_by_channel(*standby, clicks, spacing.told())
                };
                self.session.com_turned.begin();
            }
            Focus::Nav => {
                self.nav_works()?;
                let standby = &mut self.memory.nav.channels.standby;
                *standby = if is_outer {
                    nav_by_megahertz(*standby, clicks)
                } else {
                    nav_by_channel(*standby, clicks)
                };
                self.session.nav_turned.begin();
                self.settle_monitoring();
            }
            Focus::NavVolume => {
                self.nav_works()?;
                let volume = self.memory.nav.volume;
                let percent = clicks.saturating_mul(if is_outer { 10 } else { 1 });
                self.memory.nav.volume = Percent::of(volume).plus(percent).volume_or(volume);
            }
            Focus::Function => return self.turn_function(clicks, is_outer),
        }
        Ok(())
    }

    /// One click is one percent; that is assumed. Behind the stop the knob turns nothing.
    fn turn_com_volume(&mut self, clicks: i32) -> Result<(), Refused> {
        self.com_works()?;
        if self.memory.is_past_stop {
            return Err(Refused::KeyInhibited);
        }
        let volume = self.memory.com.volume;
        self.memory.com.volume = Percent::of(volume).plus(clicks).volume_or(volume);
        self.session.volume_turned.begin();
        Ok(())
    }

    fn exchange(&mut self, band: Band) -> Result<(), Refused> {
        match band {
            Band::Com => {
                self.com_works()?;
                self.activate(band);
                self.session.com_turned.end();
            }
            Band::Nav => {
                self.nav_works()?;
                self.activate(band);
                self.session.nav_turned.end();
                self.settle_monitoring();
            }
        }
        Ok(())
    }

    fn set_squelch(&mut self, is_open: bool) -> Result<(), Refused> {
        self.com_works()?;
        self.session.squelch_open = is_open;
        Ok(())
    }

    fn set_monitoring(&mut self, is_on: bool) -> Result<(), Refused> {
        self.com_works()?;
        self.session.com_monitoring = is_on;
        Ok(())
    }

    /// The controls of a radio for speech that has failed do nothing (RCM-041).
    pub(crate) const fn com_works(&self) -> Result<(), Refused> {
        if self.inputs.com_failed {
            Err(Refused::UnitFailed)
        } else {
            Ok(())
        }
    }

    /// The controls of a receiver for navigation that has failed do nothing (RNV-029).
    pub(crate) const fn nav_works(&self) -> Result<(), Refused> {
        if self.inputs.nav_failed {
            Err(Refused::UnitFailed)
        } else {
            Ok(())
        }
    }

    fn ask(&mut self, request: RadioRequest) -> Result<(), Refused> {
        if !self.setup.hears_display {
            return Err(Refused::UnitSilent);
        }
        match request {
            RadioRequest::Com(Radio::Second, request) => self.ask_com(request),
            RadioRequest::Nav(Radio::Second, request) => self.ask_nav(request),
            _ => Err(Refused::NoSuchRadio),
        }
    }

    fn ask_com(&mut self, request: ComRequest) -> Result<(), Refused> {
        self.com_works()?;
        let com = &mut self.memory.com;
        if let ComRequest::Standby(channel) | ComRequest::Active(channel) = request
            && !com.settings.spacing.has(channel)
        {
            return Err(Refused::FrequencyOutOfRange);
        }
        match request {
            ComRequest::Swap => self.activate(Band::Com),
            ComRequest::Standby(channel) => com.channels.standby = channel,
            ComRequest::Active(channel) => {
                com.channels.standby = channel;
                self.activate(Band::Com);
            }
            ComRequest::Volume(volume) => com.volume = volume,
            ComRequest::Squelch(is_open) => self.session.squelch_open = is_open,
            ComRequest::Monitor(is_on) => self.session.com_monitoring = is_on,
        }
        Ok(())
    }

    fn ask_nav(&mut self, request: NavRequest) -> Result<(), Refused> {
        self.nav_works()?;
        let nav = &mut self.memory.nav;
        match request {
            NavRequest::Swap => self.activate(Band::Nav),
            NavRequest::Standby(channel) => nav.channels.standby = channel,
            NavRequest::Active(channel) => {
                nav.channels.standby = channel;
                self.activate(Band::Nav);
            }
            NavRequest::Volume(volume) => nav.volume = volume,
        }
        self.settle_monitoring();
        Ok(())
    }
}
