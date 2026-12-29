//! What a pilot does with the radios and the audio panel.

use alloc::string::String;

use serde::{Deserialize, Serialize};

use crate::suite::radios::{Isolation, LinkCommand, Seat, TransponderMode, UserFrequencyCommand};

/// Which tuner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TunerId {
    /// A communication radio.
    Com(u8),
    /// A navigation receiver.
    Nav(u8),
}

/// Works a radio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RadioCommand {
    /// Exchanges the active and the standby frequency.
    Swap(TunerId),
    /// Tunes the standby, kilohertz.
    Standby(TunerId, u32),
    /// Tunes the active frequency, kilohertz.
    Active(TunerId, u32),
    /// Listens to the standby as well.
    Monitor(TunerId, bool),
    /// Sets the volume, zero to one.
    Volume(TunerId, f32),
    /// Opens the squelch.
    Squelch(TunerId, bool),
    /// Listens to a radio on the audio panel.
    Hear(TunerId, bool),
    /// Transmits on a communication radio.
    Microphone(u8),
    /// Turns a switch of the audio panel over.
    Audio(AudioSwitch),
    /// Plays what was last received on the radio that is talked on once more; while that
    /// plays, what was received before it.
    PlayBack,
    /// Sets an intercom volume: pilot, copilot, passengers; zero to one.
    Intercom(u8, f32),
    /// Dials a transponder code.
    Code(u16),
    /// Dials the visual code, or the one before it.
    VisualCode,
    /// Changes the transponder's mode.
    Transponder(TransponderMode),
    /// Identifies.
    Ident,
    /// Sets the flight identification.
    FlightId(String),
    /// Broadcasts position.
    Broadcast(bool),
    /// Keeps somebody off the common intercom.
    Isolate(Isolation),
    /// Changes the crew's own frequencies.
    User(UserFrequencyCommand),
    /// Works the link to the crew's own devices.
    Link(LinkCommand),
}

impl RadioCommand {
    /// The radio it is for. A split is for the second one, without which there is none.
    pub(crate) const fn radio(&self) -> Option<TunerId> {
        match self {
            Self::Swap(id)
            | Self::Standby(id, _)
            | Self::Active(id, _)
            | Self::Monitor(id, _)
            | Self::Volume(id, _)
            | Self::Squelch(id, _)
            | Self::Hear(id, _) => Some(*id),
            Self::Microphone(n) => Some(TunerId::Com(*n)),
            Self::Audio(AudioSwitch::Split) => Some(TunerId::Com(1)),
            _ => None,
        }
    }

    /// The radio that is on another active frequency once this is done.
    pub(crate) const fn tunes(&self) -> Option<TunerId> {
        match self {
            Self::Swap(id) | Self::Active(id, _) => Some(*id),
            _ => None,
        }
    }
}

/// A switch of the audio panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioSwitch {
    /// The first radio for the pilot and the second for the copilot.
    Split,
    /// The cabin speaker.
    Speaker,
    /// The marker beacon's audio.
    Marker,
    /// The marker beacon receiver's high sensitivity.
    MarkerHigh,
    /// Silence for the radio only listened to while the other is received.
    MonitorMute,
    /// Silence for the passengers while the radio in use is received.
    RadioMutesIntercom,
    /// A direction for each radio.
    Radio3d,
    /// A direction for each seat.
    Intercom3d,
    /// Somebody on the intercom, at a panel with a key for each.
    OnIntercom(Seat),
    /// The marker beacon's audio, at a panel whose key silences the beacon that is received first.
    MarkerOrMute,
    /// The telephone, at a panel with a key for it.
    Telephone,
    /// The first source of music, at a panel with a key for it.
    Music1,
    /// The second source of music.
    Music2,
}
