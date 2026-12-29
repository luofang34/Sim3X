//! The keys of the mode controller.

use crate::navdata::NavDb;
use crate::refusal::{DirectorRefusal, Refusal};
use crate::suite::Suite;
use crate::suite::afcs::{self, AfcsKey, DescentBar, ReceiverBar};
use crate::suite::beside::Beside;

/// The crew is told less than the autopilot knows: one word stands for whichever sensor is
/// missing.
impl From<afcs::Refusal> for Refusal {
    fn from(why: afcs::Refusal) -> Self {
        use afcs::Refusal as Why;
        match why {
            Why::NoAttitude | Why::NoAirData | Why::NoHeading => Self::AttitudeOrAirDataInvalid,
            Why::NotFitted => Self::NotInstalled,
            Why::ServosNotReady => Self::ServosUnavailable,
            Why::TestRuns => Self::PreflightTest,
            Why::NoGuidance => Self::NoGuidance,
            Why::NoPosition | Why::Receiver(ReceiverBar::NoPosition) => Self::NoPosition,
            Why::Receiver(ReceiverBar::NoDatabase) => Self::NoDatabase,
            Why::NoDescent => Self::NoVerticalProfile,
            Why::TooSteep => DirectorRefusal::TooSteep.into(),
            Why::AutopilotEngaged => DirectorRefusal::AutopilotEngaged.into(),
            Why::DirectorOff => DirectorRefusal::Off.into(),
            Why::NothingToAdjust => DirectorRefusal::NothingToAdjust.into(),
            Why::NoPath => DirectorRefusal::NoPath.into(),
            Why::OnGround => DirectorRefusal::OnGround.into(),
            Why::Descent(DescentBar::NoPath) => DirectorRefusal::NoVerticalPath.into(),
            Why::Descent(DescentBar::DeadReckoning) => DirectorRefusal::DeadReckoning.into(),
            Why::Descent(DescentBar::ParallelTrack) => DirectorRefusal::ParallelTrack.into(),
            Why::DescentNotAlongPlan => DirectorRefusal::NotOnGps.into(),
            Why::DescentWithReceiver => DirectorRefusal::SourceNotGps.into(),
            Why::DescentWithHeldCourse => DirectorRefusal::CourseHeld.into(),
            Why::DescentPastFinalFix => DirectorRefusal::PastFinalFix.into(),
            Why::DescentOnApproachPath => DirectorRefusal::OnApproachPath.into(),
        }
    }
}

impl Suite {
    /// Whether the director would do something with `key` now.
    #[must_use]
    pub fn would_take(&self, key: AfcsKey) -> bool {
        self.aircraft.has_own_autopilot() && self.afcs.clone().press(key, &self.situation()).is_ok()
    }

    /// Presses a key on a copy of the director, which is kept if the key did something.
    pub(in crate::suite) fn press(
        &mut self,
        key: AfcsKey,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if !self.aircraft.has_own_autopilot() {
            return Err(Refusal::NotInstalled);
        }
        let mut afcs = self.afcs.clone();
        afcs.press(key, &self.situation())?;
        self.go_on_with(afcs);
        if key == AfcsKey::TakeoffGoAround && !self.sensed.on_ground {
            self.go_missed(db, beside);
        }
        Ok(())
    }

    /// Going around on an approach with guidance chooses its missed approach.
    fn go_missed(&mut self, db: &dyn NavDb, beside: &mut dyn Beside) {
        let mut fms = self.fms.clone();
        // Not on the missed approach itself, nor on the way to an approach only loaded.
        let on_approach = self.is_on_approach();
        let steers = self.nav.cdi.is_guided();
        if on_approach && steers && fms.fly_missed(self.here(), db, beside).is_ok() {
            self.fms = fms;
            self.show_missed(on_approach, beside);
            self.navigate(beside);
        }
    }
}
