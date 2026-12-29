//! The source of the needle, and what the pointers point at.

use crate::command::NavCommand;
use crate::navdata::NavDb;
use crate::refusal::Refusal;
use crate::suite::Suite;
use crate::suite::afcs::Event;
use crate::suite::beside::Beside;
use crate::suite::nav::NavSource;

impl Suite {
    pub(in crate::suite) fn command_nav(
        &mut self,
        nav: NavCommand,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        let fitted = self.aircraft.nav_receivers;
        match nav {
            NavCommand::NextSource => {
                let mut source = self.nav.source.next();
                while matches!(source, NavSource::Vloc(n) if n >= fitted) {
                    source = source.next();
                }
                self.show(source, Some(db), beside);
            }
            NavCommand::Source(NavSource::Vloc(n)) if n >= fitted => {
                return Err(Refusal::NoSuchRadio);
            }
            NavCommand::Source(source) => self.show(source, Some(db), beside),
            NavCommand::Bearing(pointer, source) => {
                let chosen = self.nav.bearing_sources.get_mut(usize::from(pointer));
                *chosen.ok_or(Refusal::NoSuchItem)? = source;
            }
        }
        Ok(())
    }

    /// Shows `source` on the needle. The director must not go on along a course that is no
    /// longer the one shown.
    pub(in crate::suite) fn show(
        &mut self,
        source: NavSource,
        db: Option<&dyn NavDb>,
        beside: &mut dyn Beside,
    ) {
        let before = self.nav.source;
        self.nav.choose(source, &self.sensed, &self.fms, db);
        if self.nav.source != before {
            self.navigate(beside);
            self.tell_autopilot(Event::SourceChosen {
                from_plan: before == NavSource::Gps,
            });
        }
    }
}
