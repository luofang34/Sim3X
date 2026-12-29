//! What the receiver for navigation makes of the stations.

use sim3x_lines::{Direction, Guidance, NavChannel, NavFault, NavSignal, StationIdent, Volume};

use crate::inputs::KnownStation;
use crate::memory::VorInfo;
use crate::radio::SecondRadio;
use crate::times::IDENT_S;

/// Whether `channel` is one of omnidirectional ranges. Localizers have those below 112 MHz
/// whose first decimal is odd, as elsewhere in this workspace; the guide does not say so.
pub const fn is_range(channel: NavChannel) -> bool {
    channel.khz() >= 112_000 || (channel.khz() / 100).is_multiple_of(2)
}

/// What the receiver for navigation gives to the audio panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavSound {
    /// How loud it is.
    pub volume: Volume,
    /// The station whose Morse code is heard.
    pub ident: Option<StationIdent>,
}

impl SecondRadio {
    /// What is heard of the receiver for navigation. Nothing at all without power or with a
    /// fault.
    pub fn nav_sound(&self) -> Option<NavSound> {
        (self.is_working() && !self.inputs.nav_failed).then(|| NavSound {
            volume: self.memory.nav.volume,
            ident: self.sent_ident().filter(|_| self.session.ident_on),
        })
    }

    /// The signal of the station on the active channel. One that was received before the unit
    /// was tuned elsewhere is not. What belongs to a localizer, its glide slope, is in it
    /// (RNV-011, RNV-033).
    pub(crate) fn nav_signal(&self) -> Option<NavSignal> {
        let active = self.memory.nav.channels.active;
        self.signal_on(self.inputs.nav_active, active)
    }

    /// What is known of the station on the active channel.
    pub(crate) fn known_station(&self) -> Option<KnownStation> {
        let active = self.memory.nav.channels.active;
        self.inputs
            .known
            .filter(|station| station.channel == active)
    }

    fn signal_on(&self, signal: Option<NavSignal>, channel: NavChannel) -> Option<NavSignal> {
        signal.filter(|signal| !self.inputs.nav_failed && signal.channel == channel)
    }

    /// What the station on the active channel sends of itself. While the standby is listened
    /// to nobody hears it (RNV-020).
    fn sent_ident(&self) -> Option<StationIdent> {
        let signal = self.nav_signal().filter(|_| !self.session.nav_monitoring);
        signal.and_then(|signal| signal.ident)
    }

    /// The same with its channel.
    fn sent(&self) -> Option<(NavChannel, StationIdent)> {
        let active = self.memory.nav.channels.active;
        self.sent_ident().map(|ident| (active, ident))
    }

    /// The Morse code goes on for `step_s`.
    pub(crate) fn decode(&mut self, step_s: f64) {
        let sent = self.sent();
        self.session.decoder.follow(sent, step_s);
    }

    /// The name of the active station, once it was heard for long enough (RNV-012, RNV-013).
    pub(crate) fn decoded(&self) -> Option<StationIdent> {
        self.session.decoder.name(self.sent()?, IDENT_S)
    }

    /// The signal as the unit gives it to the display: with the name it has decoded, not the
    /// one that is being sent.
    pub(crate) fn given_signal(&self) -> Option<NavSignal> {
        self.nav_signal().map(|signal| NavSignal {
            ident: self.decoded(),
            ..signal
        })
    }

    pub(crate) fn nav_fault(&self) -> Option<NavFault> {
        self.inputs.nav_failed.then_some(NavFault::Failed)
    }

    /// The whole degrees of the active station that stand on the screen, from the receiver and
    /// from nothing else (RNV-025).
    pub(crate) fn shown_degrees(&self, info: VorInfo) -> Option<u16> {
        degrees(self.nav_signal(), matches!(info, VorInfo::To))
    }

    /// The radial of the standby.
    pub(crate) fn standby_radial(&self) -> Option<u16> {
        let standby = self.memory.nav.channels.standby;
        degrees(self.signal_on(self.inputs.nav_standby, standby), false)
    }

    /// Only a range can be listened to in the standby (RNV-018, RNV-021): with anything else
    /// there that ends.
    pub(crate) const fn settle_monitoring(&mut self) {
        if !is_range(self.memory.nav.channels.standby) {
            self.session.nav_monitoring = false;
        }
    }
}

/// The radial of a range, or the bearing to it, in whole degrees from 1 to 360.
fn degrees(signal: Option<NavSignal>, is_bearing: bool) -> Option<u16> {
    let Some(Guidance::Vor { radial }) = signal.map(|signal| signal.guidance) else {
        return None;
    };
    Some(whole_degrees(radial, if is_bearing { 180 } else { 0 }))
}

/// `radial` turned by `turned`. North is 360.
pub(crate) fn whole_degrees(radial: Direction, turned: u16) -> u16 {
    let nearest = (radial.get() + 0.5) as u16;
    match (nearest + turned) % 360 {
        0 => 360,
        degrees => degrees,
    }
}
