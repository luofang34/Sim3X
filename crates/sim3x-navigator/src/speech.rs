//! What the radio for speech hears and sends.

use sim3x_lines::{ComChannel, ComFault, ComState, Volume};

use crate::navigator::Navigator;
use crate::times::STUCK_S;

/// The emergency frequency, kilohertz (NCM-012).
const EMERGENCY_KHZ: u32 = 121_500;

/// The emergency frequency.
pub(crate) fn emergency() -> Option<ComChannel> {
    ComChannel::new(EMERGENCY_KHZ).ok()
}

/// Which of its channels a radio for speech lets through to the headsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// The active one.
    Active,
    /// The standby.
    Standby,
}

/// What the radio for speech gives to the headsets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComSound {
    /// Its volume.
    pub volume: Volume,
    /// The channel on which somebody is heard.
    pub heard: Option<Heard>,
    /// The noise of the receiver is heard.
    pub has_noise: bool,
    /// How loud the own voice is while transmitting, percent (sec. 15.4.4.3).
    pub sidetone: Option<u8>,
}

/// What the radio sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transmission {
    /// The channel.
    pub channel: ComChannel,
    /// Its power is reduced, since it is too hot or its supply too low (NFL-017).
    pub is_reduced: bool,
}

impl Navigator {
    /// Whether the radio for speech works without the rest of the unit: it has its supply and
    /// the rest does not reach it. That the rest being dark counts as that is assumed; the
    /// guide does not name the circumstances (NCM-016).
    fn is_com_alone(&self) -> bool {
        self.inputs.is_com_fed && (!self.is_on() || self.inputs.faults.com.is_silent)
    }

    /// What the radio for speech is on. Alone it is on the emergency frequency, whatever the
    /// window shows. None without its supply.
    pub fn com_tuned(&self) -> Option<ComChannel> {
        if self.is_com_alone() {
            emergency()
        } else {
            let active = self.memory.radios.com.channels.active;
            self.inputs.is_com_fed.then_some(active)
        }
    }

    /// The standby, while it is listened to as well (NCM-009).
    pub fn com_monitored(&self) -> Option<ComChannel> {
        let monitors = self.session.tuner.monitors && !self.is_com_alone();
        let standby = self.memory.radios.com.channels.standby;
        (monitors && self.inputs.is_com_fed).then_some(standby)
    }

    /// What it sends now.
    pub fn transmission(&self) -> Option<Transmission> {
        let faults = &self.inputs.faults.com;
        let channel = self.com_tuned().filter(|_| self.talk.sends(STUCK_S))?;
        Some(Transmission {
            channel,
            is_reduced: faults.is_hot || faults.is_low,
        })
    }

    /// What is heard of it. Nothing at all without its supply.
    pub fn com_sound(&self) -> Option<ComSound> {
        let tuned = self.com_tuned()?;
        let is_sending = self.transmission().is_some();
        let hears =
            |channel: ComChannel| !is_sending && self.inputs.received.com.contains(&Some(channel));
        // While somebody speaks on the active channel the standby waits (NCM-010).
        let heard = if hears(tuned) {
            Some(Heard::Active)
        } else {
            let standby = self.com_monitored().filter(|standby| hears(*standby));
            standby.map(|_| Heard::Standby)
        };
        Some(ComSound {
            volume: self.memory.radios.com.volume,
            heard,
            has_noise: self.session.tuner.squelch_open && !is_sending && heard.is_none(),
            sidetone: is_sending.then(|| self.sidetone()).flatten(),
        })
    }

    /// How loud the own voice is while transmitting, percent (sec. 15.4.4.3).
    fn sidetone(&self) -> Option<u8> {
        let configured = self.setup.sidetone?;
        let settings = &self.memory.settings;
        let base = if settings.sidetone_linked {
            (self.memory.radios.com.volume.get() * 100.0 + 0.5) as i32
        } else {
            i32::from(configured.min(100))
        };
        let offset = i32::from(settings.sidetone_offset.clamp(-10, 10));
        u8::try_from((base + offset).clamp(0, 100)).ok()
    }

    pub(crate) fn is_receiving(&self) -> bool {
        self.com_sound()
            .is_some_and(|sound| sound.heard == Some(Heard::Active))
    }

    /// What the unit tells the display of it.
    pub(crate) fn com_state(&self) -> ComState {
        let radios = &self.memory.radios;
        let faults = &self.inputs.faults.com;
        ComState {
            active: radios.com.channels.active,
            standby: radios.com.channels.standby,
            spacing: self.memory.settings.spacing,
            volume: radios.com.volume,
            squelch_open: self.session.tuner.squelch_open,
            monitoring: self.session.tuner.monitors,
            receiving: self.is_receiving(),
            sending: self.transmission().is_some(),
            pilot_key: self.talk.stuck(STUCK_S),
            copilot_key: None,
            fault: if self.has_failed(crate::Side::Com) {
                Some(ComFault::Failed)
            } else if faults.is_hot {
                Some(ComFault::Hot)
            } else {
                faults.is_low.then_some(ComFault::LowSupply)
            },
        }
    }
}
