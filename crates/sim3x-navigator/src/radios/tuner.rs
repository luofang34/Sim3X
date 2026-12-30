//! Working the radios by their knobs, their windows and the line from the display.

use sim3x_lines::{ComRequest, NavRequest, Radio, RadioRequest, RadioState, Refused, Volume};
use sim3x_tuning::Decoder;

use crate::action::{Key, Knob};
use crate::elapsed::Lasting;
use crate::frequency::{Frequency, Side};
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::plan::{DirectTab, DirectTouch, FindPage, GuidancePage, PlanPage, PlanTouch};
use crate::procedures::ProcedurePage;
use crate::radios::channels::{Ring, turned};
use crate::speech::emergency;
use crate::times::{EMERGENCY_HOLD_S, HIGHLIGHT_S, NAV_IN_USE_S, SWAP_HOLD_S, VOLUME_S};
use crate::user::UserPage;

/// A click of the volume knob, percent. Assumed.
const VOLUME_STEP: i32 = 5;

/// What is forgotten of the radios without power (NPW-032).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Tuner {
    /// The radio whose windows are shown and which the knobs work.
    pub(crate) side: Side,
    /// The time since it was worked, seconds.
    idle_s: f64,
    pub(crate) highlighted: Lasting,
    pub(crate) volume_shown: Lasting,
    pub(crate) squelch_open: bool,
    /// The standby for speech is listened to.
    pub(crate) monitors: bool,
    /// The Morse code is heard.
    pub(crate) ident_on: bool,
    pub(crate) decoder: Decoder,
}

impl Tuner {
    pub(crate) const fn select(&mut self, side: Side) {
        self.side = side;
        self.idle_s = 0.0;
        self.highlighted.begin();
    }

    fn pass(&mut self, step_s: f64) {
        self.highlighted.pass(step_s, HIGHLIGHT_S);
        self.volume_shown.pass(step_s, VOLUME_S);
        self.idle_s += step_s;
    }
}

impl Navigator {
    /// What the unit says of its radios on its line to the display. Without power it says
    /// nothing.
    pub fn state(&self) -> Option<RadioState> {
        self.is_on().then(|| RadioState {
            com: self.com_state(),
            nav: self.nav_state(),
        })
    }

    /// Whether a radio does not work, or does not answer the rest of the unit.
    pub(crate) const fn has_failed(&self, side: Side) -> bool {
        match side {
            Side::Com => self.inputs.faults.com.is_silent || !self.inputs.is_com_fed,
            Side::Nav => self.inputs.faults.nav.is_silent,
        }
    }

    const fn working(&self, side: Side) -> Result<(), Refused> {
        if self.has_failed(side) {
            Err(Refused::UnitFailed)
        } else {
            Ok(())
        }
    }

    /// Time goes by for the radios.
    pub(crate) fn pass_radios(&mut self, step_s: f64) {
        self.session.tuner.pass(step_s);
        self.decode(step_s);
        let keys = &mut self.session.keys;
        let is_emergency = keys.takes_hold(Key::VolumeKnob, EMERGENCY_HOLD_S);
        let is_swap = keys.takes_hold(Key::SmallKnob, SWAP_HOLD_S);
        if is_emergency {
            self.tune_emergency();
        }
        if is_swap {
            // A radio that has failed keeps its channels.
            self.swap(self.session.tuner.side).unwrap_or_default();
        }
        self.leave_failed_radio();
        self.give_knobs_back();
    }

    /// The receiver for navigation gives the knobs back when it was not worked for a while
    /// (NTN-004). That it does not while one of its pages is open is assumed.
    fn give_knobs_back(&mut self) {
        let tuner = &mut self.session.tuner;
        if self.session.pages.shown.side() == Some(tuner.side) {
            tuner.idle_s = 0.0;
        }
        if tuner.side == Side::Nav && tuner.idle_s >= NAV_IN_USE_S {
            tuner.select(Side::Com);
        }
    }

    /// The pages of a radio that has failed cannot stay open (NFL-004).
    pub(crate) fn leave_failed_radio(&mut self) {
        while let Some(side) = self.session.pages.shown.side() {
            if !self.has_failed(side) || !self.session.pages.back() {
                return;
            }
        }
    }

    /// The emergency frequency becomes active, whatever is selected or shown (NCM-012 to
    /// NCM-014). If it is that already everything stays; that is assumed.
    fn tune_emergency(&mut self) {
        let channel = emergency().filter(|_| !self.has_failed(Side::Com));
        if let Some(channel) = channel {
            self.activate(Frequency::Com(channel));
        }
    }

    /// A frequency that is active already changes nothing.
    pub(crate) fn activate(&mut self, frequency: Frequency) {
        let radios = &mut self.memory.radios;
        if radios.channels(frequency.side()).active != frequency {
            radios.activate(frequency);
        }
    }

    /// Active and standby change places (NTN-010, NTN-011).
    pub(crate) fn swap(&mut self, side: Side) -> Result<(), Refused> {
        self.working(side)?;
        self.session.tuner.idle_s = 0.0;
        let standby = self.memory.radios.channels(side).standby;
        self.memory.radios.activate(standby);
        Ok(())
    }

    /// Puts `frequency` into the standby window (NTN-017, NTN-025).
    pub(crate) fn tune_standby(&mut self, frequency: Frequency) -> Result<(), Refused> {
        self.working(frequency.side())?;
        self.session.tuner.idle_s = 0.0;
        self.memory.radios.set_standby(frequency);
        Ok(())
    }

    /// A knob is turned.
    pub(crate) fn turn(&mut self, knob: Knob, clicks: i32) -> Result<(), Refused> {
        let ring = match knob {
            Knob::Volume => return self.turn_volume(clicks),
            Knob::Large => Ring::Large,
            Knob::Small => Ring::Small,
        };
        let spacing = self.memory.settings.spacing;
        match &mut self.session.pages.shown {
            Page::Dial(dial) if dial.asks.is_none() => {
                dial.entry.turn(ring, clicks);
                Ok(())
            }
            // What they do on the other keypads no document at hand tells.
            Page::Dial(_)
            | Page::Fuel(..)
            | Page::Amount(..)
            | Page::OwnName(..)
            | Page::Plan(
                PlanPage::Ident(_) | PlanPage::Number(..) | PlanPage::Find(_, FindPage::Words(..)),
            )
            | Page::User(
                UserPage::Name(_)
                | UserPage::Comment(_)
                | UserPage::Number(..)
                | UserPage::Coordinates(_),
            )
            | Page::Guidance(GuidancePage::Course(_))
            | Page::Procedures(ProcedurePage::Channel(..)) => Err(Refused::KeyInhibited),
            Page::Utilities(page) if page.is_typed_on() => Err(Refused::KeyInhibited),
            // They lead to another waypoint (fig. 5-3); that the first click is only that is
            // assumed.
            Page::Plan(PlanPage::Direct(page)) if page.tab == DirectTab::Waypoint => {
                self.touch_plan(PlanTouch::Direct(DirectTouch::Waypoint))
            }
            _ => {
                let side = self.session.tuner.side;
                let standby = self.memory.radios.channels(side).standby;
                self.tune_standby(turned(standby, ring, clicks, spacing))
            }
        }
    }

    /// The volume of the radio that is selected (NUN-011, NUN-012).
    fn turn_volume(&mut self, clicks: i32) -> Result<(), Refused> {
        let side = self.session.tuner.side;
        self.working(side)?;
        let volume = self.memory.radios.volume_mut(side);
        let after = percent(*volume).saturating_add(clicks.saturating_mul(VOLUME_STEP));
        *volume = Volume::new(after.clamp(0, 100) as f32 / 100.0)?;
        self.session.tuner.idle_s = 0.0;
        self.session.tuner.volume_shown.begin();
        Ok(())
    }

    /// A brief press of the volume knob: squelch, or the Morse code (NUN-013, NUN-014).
    pub(crate) fn press_volume_knob(&mut self) -> Result<(), Refused> {
        self.working(self.session.tuner.side)?;
        let tuner = &mut self.session.tuner;
        tuner.idle_s = 0.0;
        match tuner.side {
            Side::Com => tuner.squelch_open = !tuner.squelch_open,
            Side::Nav => tuner.ident_on = !tuner.ident_on,
        }
        Ok(())
    }

    /// The display works the radios over its line.
    pub(crate) fn ask(&mut self, request: RadioRequest) -> Result<(), Refused> {
        match request {
            RadioRequest::Com(Radio::First, request) => self.ask_com(request),
            RadioRequest::Nav(Radio::First, request) => self.ask_nav(request),
            RadioRequest::Com(Radio::Second, _)
            | RadioRequest::Nav(Radio::Second, _)
            | RadioRequest::Transponder(_) => Err(Refused::NoSuchRadio),
        }
    }

    fn ask_com(&mut self, request: ComRequest) -> Result<(), Refused> {
        self.working(Side::Com)?;
        match request {
            ComRequest::Swap => return self.swap(Side::Com),
            ComRequest::Standby(channel) => {
                let frequency = self.tunable(Frequency::Com(channel))?;
                self.memory.radios.set_standby(frequency);
            }
            ComRequest::Active(channel) => {
                let frequency = self.tunable(Frequency::Com(channel))?;
                self.activate(frequency);
            }
            ComRequest::Volume(volume) => self.memory.radios.com.volume = volume,
            ComRequest::Squelch(is_open) => self.session.tuner.squelch_open = is_open,
            ComRequest::Monitor(is_on) => self.session.tuner.monitors = is_on,
        }
        Ok(())
    }

    fn ask_nav(&mut self, request: NavRequest) -> Result<(), Refused> {
        self.working(Side::Nav)?;
        match request {
            NavRequest::Swap => return self.swap(Side::Nav),
            NavRequest::Standby(channel) => {
                self.memory.radios.set_standby(Frequency::Nav(channel));
            }
            NavRequest::Active(channel) => self.activate(Frequency::Nav(channel)),
            NavRequest::Volume(volume) => self.memory.radios.nav.volume = volume,
        }
        Ok(())
    }

    /// `frequency`, if the radio is set to channels like it.
    pub(crate) const fn tunable(&self, frequency: Frequency) -> Result<Frequency, Refused> {
        if frequency.is_tunable(self.memory.settings.spacing) {
            Ok(frequency)
        } else {
            Err(Refused::FrequencyOutOfRange)
        }
    }
}

/// A volume in whole percent.
pub(crate) fn percent(volume: Volume) -> i32 {
    (volume.get() * 100.0 + 0.5) as i32
}
