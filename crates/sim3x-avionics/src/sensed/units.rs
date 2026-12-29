//! What the radio units tell of themselves. A unit that says nothing is healthy.

use serde::{Deserialize, Serialize};

use crate::command::TunerId;

/// Why a communication radio needs the crew's attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComFault {
    /// The pilot's push-to-talk key has been held too long, and is ignored.
    PilotKeyStuck,
    /// The copilot's push-to-talk key has been held too long, and is ignored.
    CopilotKeyStuck,
    /// Both push-to-talk keys have been held too long, and are ignored.
    BothKeysStuck,
    /// The transmitter does not work.
    Transmitter,
    /// The unit is too hot.
    Hot,
    /// The unit's supply is too low.
    LowSupply,
    /// Nothing comes from the unit: it has no power, or its line is broken.
    Silent,
    /// Nothing has come from the unit since the display came on, which does not know of it yet.
    Unheard,
}

impl ComFault {
    /// What the crew reads; for a silent radio its name, across its failed box.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::PilotKeyStuck => "PILOT PTT STUCK",
            Self::CopilotKeyStuck => "COPILOT PTT STUCK",
            Self::BothKeysStuck => "BOTH PTT STUCK",
            Self::Transmitter => "TX HARDWARE FAULT",
            Self::Hot => "TEMP TOO HIGH",
            Self::LowSupply => "SUPPLY VOLTAGE LOW",
            Self::Silent | Self::Unheard => "COM",
        }
    }

    /// Whether a talk key that leads to the radio is held, though it is ignored.
    pub(crate) const fn is_key_stuck(self) -> bool {
        matches!(
            self,
            Self::PilotKeyStuck | Self::CopilotKeyStuck | Self::BothKeysStuck
        )
    }

    /// Whether nothing goes out from the radio.
    pub(crate) const fn silences(self) -> bool {
        matches!(self, Self::BothKeysStuck | Self::Transmitter) || self.is_silence()
    }

    /// Whether nothing comes from the radio.
    pub(crate) const fn is_silence(self) -> bool {
        matches!(self, Self::Silent | Self::Unheard)
    }
}

/// Why a navigation receiver needs the crew's attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavFault {
    /// The receiver works, but needs service.
    NeedsService,
    /// The receiver has failed.
    Failed,
    /// The glideslope receiver works, but needs service.
    GlideslopeNeedsService,
    /// The glideslope receiver has failed.
    GlideslopeFailed,
    /// The remote transfer key is stuck.
    TransferKeyStuck,
    /// Nothing comes from the unit: it has no power, or its line is broken.
    Silent,
    /// Nothing has come from the unit since the display came on, which does not know of it yet.
    Unheard,
}

impl NavFault {
    /// What the crew reads; for a silent receiver its name, across its failed box.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::NeedsService => "VLOC NEEDS SERVICE",
            Self::Failed => "VLOC FAIL",
            Self::GlideslopeNeedsService => "GS NEEDS SERVICE",
            Self::GlideslopeFailed => "GS FAIL",
            Self::TransferKeyStuck => "RMT TRANSFER STUCK",
            Self::Silent | Self::Unheard => "NAV",
        }
    }

    /// Whether nothing comes from the receiver.
    pub(crate) const fn is_silence(self) -> bool {
        matches!(self, Self::Silent | Self::Unheard)
    }
}

/// Why the transponder needs the crew's attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransponderFault {
    /// The unit reports a fault.
    Failed,
    /// The unit is not configured for this aircraft.
    Misconfigured,
    /// Nothing comes from the unit: it has no power, or its line is broken.
    Silent,
}

impl TransponderFault {
    /// What the crew reads: the name of the unit when it is silent, across its failed box.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Failed => "XPDR FAULT",
            Self::Misconfigured => "XPDR CONFIG ERROR",
            Self::Silent => "XPDR",
        }
    }
}

/// What the radio units report beside what they receive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RadioUnits {
    /// What is wrong with each communication radio.
    pub com: [Option<ComFault>; 2],
    /// What is wrong with each navigation receiver.
    pub nav: [Option<NavFault>; 2],
    /// The communication radios without power, of which nothing is heard. The display knows no
    /// more of one than that it is silent, as it is with a broken line too.
    pub com_unpowered: [bool; 2],
    /// The navigation receivers without power, likewise.
    pub nav_unpowered: [bool; 2],
    /// What is wrong with the transponder.
    pub transponder: Option<TransponderFault>,
    /// Nothing comes from the audio panel. No message tells of it.
    pub audio_panel_silent: bool,
    /// The talk keys of the pilot and the copilot that the audio panel finds held, wherever they
    /// lead; none if nobody tells of them.
    pub talk_keys: [bool; 2],
    /// The transponder has just answered an interrogation.
    pub replying: bool,
    /// The marker beacon that only a receiver on high sensitivity picks up: 0 outer,
    /// 1 middle, 2 inner.
    pub faint_marker: Option<u8>,
    /// The transponder sends nothing: it has no power, or its sending part has failed. The
    /// display knows no more of it than what `transponder` says.
    pub transponder_mute: bool,
}

impl RadioUnits {
    /// Whether nothing is heard from the radio `id`: what it was tuned to last is then no
    /// more known than what it does.
    #[must_use]
    pub fn is_silent(&self, id: TunerId) -> bool {
        match id {
            TunerId::Com(n) => of(&self.com, n).is_some_and(ComFault::is_silence),
            TunerId::Nav(n) => of(&self.nav, n).is_some_and(NavFault::is_silence),
        }
    }

    /// Whether the display does not know that there is a radio `id`, since nothing has come from
    /// it yet.
    #[must_use]
    pub fn is_unheard(&self, id: TunerId) -> bool {
        match id {
            TunerId::Com(n) => of(&self.com, n) == Some(ComFault::Unheard),
            TunerId::Nav(n) => of(&self.nav, n) == Some(NavFault::Unheard),
        }
    }
}

/// What is wrong with the radio at the index.
fn of<T: Copy>(faults: &[Option<T>; 2], index: u8) -> Option<T> {
    faults.get(usize::from(index)).copied().flatten()
}
