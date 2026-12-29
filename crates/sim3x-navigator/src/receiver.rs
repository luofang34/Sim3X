//! What the receiver for navigation makes of the stations.

use sim3x_lines::{Guidance, NavChannel, NavFault, NavSignal, NavState, StationIdent, Volume};

use crate::frequency::Side;
use crate::navigator::Navigator;
use crate::times::IDENT_S;

/// What the receiver for navigation gives to the headsets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavSound {
    /// Its volume.
    pub volume: Volume,
    /// The station whose Morse code is heard (NNV-002).
    pub ident: Option<StationIdent>,
}

impl Navigator {
    /// What the receiver for navigation is on. None without power.
    pub fn nav_tuned(&self) -> Option<NavChannel> {
        self.is_on()
            .then_some(self.memory.radios.nav.channels.active)
    }

    /// What is heard of it.
    pub fn nav_sound(&self) -> Option<NavSound> {
        let works = self.is_on() && !self.has_failed(Side::Nav);
        works.then(|| NavSound {
            volume: self.memory.radios.nav.volume,
            ident: self
                .nav_signal()
                .and_then(|signal| signal.ident)
                .filter(|_| self.session.tuner.ident_on),
        })
    }

    /// The signal of the station on the active channel. One that was received before the unit
    /// was tuned elsewhere is not. Without its own receiver the glide slope is missing, and
    /// the rest goes on (NFL-006).
    pub(crate) fn nav_signal(&self) -> Option<NavSignal> {
        let active = self.memory.radios.nav.channels.active;
        let signal = self.inputs.received.nav?;
        if self.has_failed(Side::Nav) || signal.channel != active {
            return None;
        }
        let guidance = match signal.guidance {
            Guidance::Localizer { course, right, .. }
                if self.inputs.faults.glideslope.is_silent =>
            {
                Guidance::Localizer {
                    course,
                    right,
                    up: None,
                }
            }
            same => same,
        };
        Some(NavSignal { guidance, ..signal })
    }

    /// The Morse code goes on for `step_s`.
    pub(crate) fn decode(&mut self, step_s: f64) {
        let sent = self.sent_ident();
        self.session.tuner.decoder.follow(sent, step_s);
    }

    fn sent_ident(&self) -> Option<(NavChannel, StationIdent)> {
        let signal = self.nav_signal()?;
        signal.ident.map(|ident| (signal.channel, ident))
    }

    /// The name of the active station, once its code was received for long enough. It comes
    /// from there and from nothing else (NNV-003 to NNV-005).
    pub(crate) fn decoded(&self) -> Option<StationIdent> {
        let sent = self.sent_ident()?;
        self.session.tuner.decoder.name(sent, IDENT_S)
    }

    /// What the unit tells the display of it.
    pub(crate) fn nav_state(&self) -> NavState {
        let nav = &self.memory.radios.nav;
        let faults = &self.inputs.faults;
        NavState {
            active: nav.channels.active,
            standby: nav.channels.standby,
            volume: nav.volume,
            ident_audible: self.session.tuner.ident_on,
            monitoring: false,
            signal: self.nav_signal().map(|signal| NavSignal {
                ident: self.decoded(),
                ..signal
            }),
            fault: if self.has_failed(Side::Nav) {
                Some(NavFault::Failed)
            } else if faults.glideslope.is_silent {
                Some(NavFault::GlideslopeFailed)
            } else if faults.nav.needs_service {
                Some(NavFault::NeedsService)
            } else {
                let needs_service = faults.glideslope.needs_service;
                needs_service.then_some(NavFault::GlideslopeNeedsService)
            },
        }
    }
}
