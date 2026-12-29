//! What the radio for speech hears and sends.

use sim3x_lines::{ComChannel, ComFault, Volume};
use sim3x_tuning::Press;

use crate::action::Key;
use crate::radio::SecondRadio;
use crate::settings::{Percent, SidetoneBase};
use crate::times::STUCK_S;
use crate::view::SoftKey;

/// The power of the transmitter, watts (RCM-036).
const WATTS: f64 = 10.0;
/// Its power with the bought feature, watts (RCM-037).
const HIGH_WATTS: f64 = 16.0;

/// How the receiver for speech tells a signal from noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Squelch {
    /// By itself.
    Automatic,
    /// By a threshold that was set by hand.
    Threshold(Percent),
    /// Not at all: everything is heard.
    Open,
}

/// Which of its channels a radio for speech lets through to the headsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// The active one.
    Active,
    /// The standby.
    Standby,
}

/// What the radio for speech gives to the audio panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComSound {
    /// How loud what is received and the noise are.
    pub volume: Volume,
    /// The channel on which somebody is heard.
    pub heard: Option<Heard>,
    /// The noise of the receiver is heard (RCM-048).
    pub has_noise: bool,
    /// How loud the own voice is, while the radio sends (RCM-031).
    pub sidetone: Option<Percent>,
}

/// What the radio sends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transmission {
    /// The channel.
    pub channel: ComChannel,
    /// Its power, watts.
    pub watts: f64,
}

impl SecondRadio {
    /// What it sends now.
    pub fn transmission(&self) -> Option<Transmission> {
        self.is_sending().then_some(Transmission {
            channel: self.memory.com.channels.active,
            watts: self.watts(),
        })
    }

    /// What its transmitter has, watts.
    pub(crate) const fn watts(&self) -> f64 {
        if self.setup.has_high_power {
            HIGH_WATTS
        } else {
            WATTS
        }
    }

    /// What is heard of the radio for speech. Nothing at all without power or with a fault.
    pub fn com_sound(&self) -> Option<ComSound> {
        if !self.is_working() || self.inputs.com_failed {
            return None;
        }
        let is_sending = self.is_sending();
        let heard = if self.is_receiving() {
            Some(Heard::Active)
        } else {
            self.hears_standby().then_some(Heard::Standby)
        };
        Some(ComSound {
            volume: self.memory.com.volume,
            heard,
            has_noise: self.session.squelch_open && !is_sending && heard != Some(Heard::Active),
            sidetone: is_sending.then(|| self.sidetone()),
        })
    }

    /// The talk keys that are held. A soft key that is one counts as the first; that is assumed.
    pub(crate) fn talk_keys(&self) -> [bool; 2] {
        let [first, second] = self.inputs.talk;
        let keys = [Key::UpperSoft, Key::LowerSoft].into_iter();
        let mut talking = keys.zip(self.soft_keys()).filter(|(key, does)| {
            *does == Some(SoftKey::Talk) && self.session.keys.get(*key) != Press::Up
        });
        [first || talking.next().is_some(), second]
    }

    /// The time of a talk key that is held counts by itself, so that the message can name it.
    /// A key may be stuck while the other one still sends.
    pub(crate) fn is_sending(&self) -> bool {
        self.is_working()
            && !self.inputs.com_failed
            && self.session.talk.iter().any(|key| key.sends(STUCK_S))
    }

    /// Whether somebody is received on the active channel. The radio hears nothing while it
    /// sends.
    pub(crate) fn is_receiving(&self) -> bool {
        self.receives(self.memory.com.channels.active)
    }

    /// Whether somebody is received on the standby while that is listened to.
    pub(crate) fn hears_standby(&self) -> bool {
        self.session.com_monitoring && self.receives(self.memory.com.channels.standby)
    }

    fn receives(&self, channel: ComChannel) -> bool {
        !self.inputs.com_failed
            && !self.is_sending()
            && self.inputs.com_heard.contains(&Some(channel))
    }

    pub(crate) fn com_fault(&self) -> Option<ComFault> {
        self.inputs.com_failed.then_some(ComFault::Failed)
    }

    pub(crate) const fn squelch(&self) -> Squelch {
        let settings = &self.memory.com.settings;
        if self.session.squelch_open {
            Squelch::Open
        } else if settings.is_squelch_by_hand {
            Squelch::Threshold(settings.threshold)
        } else {
            Squelch::Automatic
        }
    }

    /// The loudness of the own voice (RCM-032, RCM-034, RCM-035).
    fn sidetone(&self) -> Percent {
        let settings = &self.memory.com.settings;
        let base = match settings.sidetone {
            SidetoneBase::Fixed => self.setup.sidetone,
            SidetoneBase::ComVolume => Percent::of(self.memory.com.volume),
        };
        base.plus(i32::from(settings.sidetone_offset.get()))
    }
}
