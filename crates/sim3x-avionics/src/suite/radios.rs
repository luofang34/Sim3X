//! The communication and navigation radios, the audio panel and the transponder.

mod command;
mod intercom;
mod keys;
mod knob;
mod lamps;
mod mix;
mod panel;
mod recorder;
mod transponder;
mod tuner;
mod view;
mod wireless;
mod wires;

#[cfg(test)]
mod tests;

use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

pub use keys::{AudioKey, HeldKeys};
pub use knob::{AudioKnob, Cursor, Distribution, PanelVolumes};
pub use lamps::{AUDIO_LAMPS, AudioLamp, AudioLamps};
pub use mix::{AudioMix, AudioSource, Headset, Heard, MutedBy, Seat};
pub use panel::{AudioPanel, Isolation};
pub use recorder::{Playing, Recorder};
pub use transponder::{Broadcast, Operation, Reply, Transponder, TransponderMode, VFR_CODE};
pub use tuner::{
    Band, Tuner, USER_FREQUENCIES, USER_NAME, UserFrequency, UserFrequencyCommand, written,
};
pub use view::RadioView;
pub use wireless::{DEVICE_NAME, DeviceLink, LinkCommand, LinkStage, PairedDevice, Wireless};

use crate::aircraft::{Aircraft, AudioPanelKind};
use crate::sensed::units::{ComFault, NavFault};
use crate::sensed::{Broadcasts, NavGuidance, Sensed, Word};
use crate::suite::beside::Beside;
use recorder::Received;

/// Emergency frequency, kilohertz.
pub const GUARD_KHZ: u32 = 121_500;

/// Every radio in the aircraft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Radios {
    /// The communication radios.
    pub com: [Tuner; 2],
    /// The navigation receivers.
    pub nav: [Tuner; 2],
    /// The audio panel.
    pub audio: AudioPanel,
    /// The transponder.
    pub transponder: Transponder,
    /// The crew's own frequencies.
    pub user: Vec<UserFrequency>,
    /// The link to the crew's own devices.
    pub wireless: Wireless,
}

impl Radios {
    /// The radios as they come up in `aircraft`.
    #[must_use]
    pub fn new(aircraft: &Aircraft) -> Self {
        Self {
            com: [
                Tuner::new(Band::Com, 122_800, GUARD_KHZ),
                Tuner::new(Band::Com, GUARD_KHZ, 122_750),
            ],
            nav: [
                Tuner::new(Band::Nav, 110_300, 113_000),
                Tuner::new(Band::Nav, 113_000, 110_300),
            ],
            audio: AudioPanel::first_of(aircraft.fitted.audio_panel),
            transponder: Transponder::new(&aircraft.registration),
            user: Vec::new(),
            wireless: Wireless::default(),
        }
    }

    /// Follows the units, and takes away what one that has failed cannot give. The units are
    /// heard from `beside`, once the readings are as the display takes them. The audio panel is of
    /// this `kind`.
    pub(super) fn step(
        &mut self,
        sensed: &mut Sensed,
        kind: AudioPanelKind,
        dt_s: f64,
        beside: &mut dyn Beside,
    ) {
        let units = sensed.units;
        for (receiving, fault) in sensed.com_receiving.iter_mut().zip(units.com) {
            *receiving &= !fault.is_some_and(ComFault::is_silence);
        }
        let radios = sensed.audio.iter().zip(units.com);
        for (words, (told, fault)) in sensed.broadcasts.iter_mut().zip(radios) {
            let is_heard = match told {
                Some(audio) => audio.speech.is_some(),
                None => !fault.is_some_and(ComFault::is_silence),
            };
            if !is_heard {
                *words = Broadcasts::default();
            }
        }
        for (sending, fault) in sensed.com_transmitting.iter_mut().zip(units.com) {
            *sending &= !fault.is_some_and(ComFault::silences);
        }
        for (signal, fault) in sensed.nav.iter_mut().zip(units.nav) {
            match fault {
                Some(NavFault::Failed | NavFault::Silent | NavFault::Unheard) => *signal = None,
                Some(NavFault::GlideslopeFailed) => {
                    if let Some(NavGuidance::Localizer { up_deg, .. }) =
                        signal.as_mut().map(|signal| &mut signal.guidance)
                    {
                        *up_deg = None;
                    }
                }
                _ => {}
            }
        }
        let faint = units.faint_marker.filter(|_| self.audio.marker_high);
        sensed.marker = sensed.marker.or(faint);
        self.audio.follow_marker(sensed.marker);
        if sensed.audio_panel_works() {
            self.audio.hold_keys(dt_s);
            self.audio.rest_knob(dt_s);
            self.record(sensed, kind, dt_s);
        } else {
            self.audio.lose_power();
        }
        beside.listen(&mut self.view(), sensed, dt_s);
        self.wireless.step(&sensed.devices, sensed.uptime_s);
    }

    /// Has the recorder follow what is received in the `dt_s` seconds of this step.
    fn record(&mut self, sensed: &Sensed, kind: AudioPanelKind, dt_s: f64) {
        let radio = self.audio.recorded_radio();
        let [first, second] = self.audio.com_selected();
        let calls = [
            first && self.receives(sensed, 0),
            second && self.receives(sensed, 1),
        ];
        let received = Received {
            radio,
            words: self.said_on(sensed, radio),
            calls,
        };
        let recorder = &mut self.audio.recorder;
        recorder.step(received, kind.recorder(), sensed.uptime_s, dt_s);
    }

    /// The broadcast that communication radio `n` gives now, word by word: that on its active
    /// frequency, or else that on the standby frequency while it listens to that.
    #[must_use]
    pub fn said_on<'a>(&self, sensed: &'a Sensed, n: u8) -> &'a [Word] {
        let Some(broadcasts) = sensed.broadcasts.get(usize::from(n)) else {
            return &[];
        };
        let monitors = || self.speech(sensed, n).is_some_and(|speech| speech.monitors);
        if broadcasts.active.is_empty() && monitors() {
            &broadcasts.standby
        } else {
            &broadcasts.active
        }
    }
}
