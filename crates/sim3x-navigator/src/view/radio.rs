//! The windows of the radio that is selected.

use sim3x_lines::StationIdent;

use sim3x_tuning::Pair;

use crate::frequency::{Side, Written};
use crate::navigator::Navigator;
use crate::radios::tuner::percent;
use crate::stations::Found;

/// The two windows of one of the radios, the active frequency above the standby (NTN-002).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadioWindow {
    /// Which radio.
    pub side: Side,
    /// It does not work: a red cross stands over both windows (NFL-002, NFL-003).
    pub is_failed: bool,
    /// The frequencies.
    pub frequencies: Pair<Written>,
    /// The stations under them, from the position and the database.
    pub stations: Pair<Option<Found>>,
    /// The station above the active frequency, from its Morse code (NNV-003).
    pub decoded: Option<StationIdent>,
    /// The standby window is highlighted. Without that its figures are cyan (NTN-006).
    pub is_highlighted: bool,
    /// The volume in percent, for the figure and the wedge, just after it was changed
    /// (NCM-004).
    pub volume: Option<u8>,
    /// What stands to the right of the name of the radio.
    pub sign: Option<RadioSign>,
    /// 'SQ' stands above the active frequency (NCM-006).
    pub has_open_squelch: bool,
    /// 'MON' stands beside the standby frequency (NCM-009).
    pub is_monitoring: bool,
    /// 'ID' stands in the window of the active frequency (NNV-002).
    pub has_ident: bool,
}

/// What the radio for speech does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RadioSign {
    /// It receives (NCM-007).
    Receiving,
    /// It sends (NCM-008).
    Sending,
}

impl RadioSign {
    /// Its letters.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Receiving => "RX",
            Self::Sending => "TX",
        }
    }
}

impl Navigator {
    pub(super) fn radio_window(&self) -> RadioWindow {
        let tuner = &self.session.tuner;
        let (side, radios) = (tuner.side, &self.memory.radios);
        let is_com = side == Side::Com;
        let channels = radios.channels(side);
        let spacing = self.memory.settings.spacing;
        let volume = match side {
            Side::Com => radios.com.volume,
            Side::Nav => radios.nav.volume,
        };
        let sign = if self.transmission().is_some() {
            Some(RadioSign::Sending)
        } else {
            self.is_receiving().then_some(RadioSign::Receiving)
        };
        RadioWindow {
            side,
            is_failed: self.has_failed(side),
            frequencies: Pair {
                active: channels.active.written(spacing),
                standby: channels.standby.written(spacing),
            },
            stations: Pair {
                active: self.found(channels.active),
                standby: self.found(channels.standby),
            },
            decoded: self.decoded().filter(|_| !is_com),
            is_highlighted: tuner.highlighted.is_on(),
            volume: tuner
                .volume_shown
                .is_on()
                .then(|| u8::try_from(percent(volume)).unwrap_or(100)),
            sign: sign.filter(|_| is_com),
            has_open_squelch: is_com && tuner.squelch_open,
            is_monitoring: is_com && tuner.monitors,
            has_ident: !is_com && tuner.ident_on,
        }
    }
}
