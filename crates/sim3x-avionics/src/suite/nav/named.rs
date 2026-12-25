//! What the navigation receivers are for, and what they are called: their frequency decides
//! both, and never what is heard on it.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;

use super::SourceKind;
use crate::command::TunerId;
use crate::suite::Suite;

impl SourceKind {
    /// What transmits on `khz`, a frequency of the navigation band: localizers have those
    /// below 112 MHz whose first decimal is odd.
    #[must_use]
    pub const fn on(khz: u32) -> Self {
        if khz < 112_000 && khz / 100 % 2 == 1 {
            Self::Localizer
        } else {
            Self::Vor
        }
    }
}

impl Suite {
    /// What the receiver at the index is tuned to; none while it does not tell its frequency.
    pub(in crate::suite) fn receiver_kind(&self, receiver: u8) -> Option<SourceKind> {
        let id = TunerId::Nav(receiver);
        let tuner = self.radios.tuner(id)?;
        let tells = !self.sensed.units.is_silent(id);
        tells.then(|| SourceKind::on(tuner.active_khz))
    }

    /// What the receiver at the index is called where the crew chooses it or follows it. The
    /// only one aboard has no number.
    #[must_use]
    pub fn receiver_name(&self, receiver: u8) -> String {
        let name = match self.receiver_kind(receiver) {
            Some(SourceKind::Localizer) => "LOC",
            Some(_) => "VOR",
            None => "VLOC",
        };
        if self.aircraft.nav_receivers > 1 {
            format!("{name}{}", receiver.saturating_add(1))
        } else {
            name.to_owned()
        }
    }
}
