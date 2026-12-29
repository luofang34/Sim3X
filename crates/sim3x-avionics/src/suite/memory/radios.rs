//! The radios as the power comes back.

use crate::suite::Suite;
use crate::suite::radios::Radios;

impl Suite {
    pub(in crate::suite) fn recall_radios(&mut self, kept: Option<Radios>) {
        if let Some(radios) = kept {
            let mode = self.radios.transponder.mode;
            self.radios = Radios {
                transponder: radios.transponder.restarted(mode),
                wireless: radios.wireless.restarted(),
                audio: radios.audio.restarted(),
                ..radios
            };
        }
    }
}
