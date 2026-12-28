//! What a radio for speech and navigation tells the display: the one in the navigator and the
//! second one alike.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::{
    ComChannel, Direction, Miles, NavChannel, Offset, Seconds, SlopeOffset, StationIdent, Volume,
};

/// What a unit tells of both its receivers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadioState {
    /// The communication radio.
    pub com: ComState,
    /// The navigation receiver.
    pub nav: NavState,
}

/// What a communication radio tells of itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComState {
    /// The channel in use.
    pub active: ComChannel,
    /// The channel waiting.
    pub standby: ComChannel,
    /// How far apart the channels are that its crew can tune.
    pub spacing: ComSpacing,
    /// Its volume.
    pub volume: Volume,
    /// The automatic squelch is off, so the receiver is always heard.
    pub squelch_open: bool,
    /// The standby channel is listened to as well.
    pub monitoring: bool,
    /// It is receiving.
    pub receiving: bool,
    /// It is transmitting.
    pub sending: bool,
    /// The pilot's push-to-talk key is stuck.
    pub pilot_key: Option<StuckKey>,
    /// The copilot's push-to-talk key is stuck.
    pub copilot_key: Option<StuckKey>,
    /// What is wrong with it.
    pub fault: Option<ComFault>,
}

/// How far apart the channels of a communication radio are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ComSpacing {
    /// 25 kHz: the wide channels alone.
    Wide,
    /// 8.33 kHz: the narrow channels, and the wide ones between them.
    Narrow,
}

/// A push-to-talk key that the radio finds held too long, and ignores. Whoever is told may
/// have a longer limit of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StuckKey {
    /// How long it has been held, if the radio tells.
    pub held: Option<Seconds>,
}

/// What a communication radio finds wrong with itself. A stuck key is told apart from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComFault {
    /// The radio has failed.
    Failed,
    /// The transmitter does not work. The receiver does.
    Transmitter,
    /// The unit is too hot.
    Hot,
    /// The unit's supply is too low.
    LowSupply,
}

/// What a navigation receiver tells of itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavState {
    /// The channel in use.
    pub active: NavChannel,
    /// The channel waiting.
    pub standby: NavChannel,
    /// Its volume.
    pub volume: Volume,
    /// The Morse code of the station is let through to be heard.
    pub ident_audible: bool,
    /// The standby channel is monitored as well.
    pub monitoring: bool,
    /// What it receives, while that can be used.
    pub signal: Option<NavSignal>,
    /// What is wrong with it.
    pub fault: Option<NavFault>,
}

/// What a navigation receiver finds wrong with itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
}

/// What a navigation receiver makes of a station.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavSignal {
    /// The channel it was received on. Just after tuning that is not the active one yet.
    pub channel: NavChannel,
    /// The station's name, once it is decoded.
    pub ident: Option<StationIdent>,
    /// The guidance it gives.
    pub guidance: Guidance,
    /// The distance to a station for measuring it in the same place.
    pub distance: Option<Miles>,
}

/// The guidance of a navigation signal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Guidance {
    /// An omnidirectional range.
    Vor {
        /// The magnetic radial the aircraft is on.
        radial: Direction,
    },
    /// A localizer.
    Localizer {
        /// The published magnetic course inbound.
        course: Direction,
        /// How far the beam lies to the right of the aircraft.
        right: Offset,
        /// How far the glide slope lies above the aircraft, if one is received.
        up: Option<SlopeOffset>,
    },
}
