//! Commands to the radios.

use crate::command::{RadioCommand, TunerId};
use crate::refusal::Refusal;
use crate::suite::Suite;
use crate::suite::afcs::Event;
use crate::suite::beside::Beside;
use crate::suite::nav::{NavSource, SourceKind};

impl Suite {
    fn retuned(&mut self, id: TunerId) {
        if let (TunerId::Nav(n), NavSource::Vloc(selected)) = (id, self.nav.source)
            && n == selected
            && self.nav.cdi.kind != SourceKind::Gps
        {
            self.tell_autopilot(Event::StationTuned);
        }
    }

    pub(in crate::suite) fn command_radio(
        &mut self,
        radio: RadioCommand,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if radio.radio().is_some_and(|id| !self.aircraft.has_radio(id)) {
            return Err(Refusal::NoSuchRadio);
        }
        let tuned = radio.tunes();
        self.radios.command(radio, &self.sensed, beside)?;
        if let Some(id) = tuned {
            self.retuned(id);
        }
        Ok(())
    }
}
