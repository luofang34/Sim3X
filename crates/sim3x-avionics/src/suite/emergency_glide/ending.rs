//! What a glide leaves alone while it is flown, and how it ends.

use crate::navdata::NavDb;
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::afcs::{Event, Glide};
use crate::suite::alerts::Sound;
use crate::suite::beside::Beside;
use crate::suite::fms::PlanCommand;
use crate::suite::{AROUND_EVERY_S, Suite};

/// Why a glide ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::suite) enum Ending {
    /// The crew no longer wants it.
    Cancelled,
    /// The crew flies direct to somewhere.
    ElsewhereBound,
    /// The aircraft stands, or the external navigator no longer leads. What is flown is flown
    /// on.
    Over,
}

impl Suite {
    /// Whether `plan` may be done now. While a glide has put the plan of the external
    /// navigator aside, there is none to work on; flying direct to somewhere ends the glide.
    pub(in crate::suite) fn may_change_plan(&self, plan: &PlanCommand) -> Result<(), Refusal> {
        let direct = matches!(plan, PlanCommand::DirectTo(..));
        if direct || !plan.changes_way() {
            return Ok(());
        }
        self.may_fly_other_plan()
    }

    /// The same for a whole plan that the external navigator is to fly instead.
    pub(in crate::suite) fn may_fly_other_plan(&self) -> Result<(), Refusal> {
        let flown = self.emergency_glide.active.as_ref();
        if flown.is_some_and(|glide| glide.replaced.is_some()) {
            return Err(PlanRefusal::PutAside.into());
        }
        Ok(())
    }

    /// Ends the glide that is being flown, if one is. The plan it has put aside comes back
    /// only when the crew cancels it: after a landing there is nothing left to fly it with,
    /// and a course the crew has just chosen stays.
    pub(in crate::suite) fn end_glide(
        &mut self,
        ending: Ending,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) {
        let Some(glide) = self.emergency_glide.active.take() else {
            return;
        };
        let mut fms = self.fms.clone();
        fms.release_scale(self.here(), beside);
        if ending != Ending::Over {
            self.tell_autopilot(Event::Glide(Glide::Ends {
                leaves_course: ending == Ending::Cancelled,
            }));
            self.alerts.play(Sound::GlideCancelled);
        }
        if let Some(replaced) = glide.replaced.filter(|_| ending == Ending::Cancelled) {
            fms.give_back(&replaced, self.here(), db, beside);
        }
        self.go_on_along(fms, beside);
        self.navigate(beside);
        // The ring is that of the configured glide again.
        self.since_around_s = AROUND_EVERY_S;
    }
}
