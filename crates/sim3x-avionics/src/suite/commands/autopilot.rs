//! The keys of the mode controller.

use crate::navdata::NavDb;
use crate::refusal::{DirectorRefusal, Refusal};
use crate::suite::Suite;
use crate::suite::afcs::inputs::{Controller, DescentBar, Inputs, ReceiverBar};
use crate::suite::afcs::{self, AfcsKey, Answer};
use crate::suite::beside::Beside;

/// The crew is told less than the autopilot knows: one word stands for whichever sensor is
/// missing.
impl From<afcs::Refusal> for Refusal {
    fn from(why: afcs::Refusal) -> Self {
        use afcs::Refusal as Why;
        match why {
            Why::NoAttitude | Why::NoAirData | Why::NoHeading => Self::AttitudeOrAirDataInvalid,
            Why::NotFitted => Self::NotInstalled,
            Why::ServosNotReady | Why::NoAutopilot | Why::TestFailed => Self::ServosUnavailable,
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
            Why::Descent(DescentBar::DeadReckoning) => DirectorRefusal::DeadReckoning.into(),
            Why::Descent(DescentBar::ParallelTrack) => DirectorRefusal::ParallelTrack.into(),
            Why::Descent(_) => DirectorRefusal::NoVerticalPath.into(),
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
        let inputs = self.inputs(self.afcs.now());
        self.afcs.would_take(self.meant_by(key, &inputs), &inputs)
    }

    /// What a press of `key` asks for. After the crew has disconnected the autopilot the first
    /// press of its key ends the alert, and only the next one engages it (190-02472-00 Rev. G,
    /// section 9.2, "Disengaging the Autopilot").
    fn meant_by(&self, key: AfcsKey, inputs: &Inputs) -> AfcsKey {
        let alert = self.afcs.disconnected();
        let is_by_hand = alert.is_some_and(|alert| !alert.by_itself);
        let is_heard = inputs.units.autopilot != Controller::Unpowered;
        match key {
            AfcsKey::Autopilot if is_by_hand && is_heard => AfcsKey::Acknowledge,
            _ => key,
        }
    }

    /// Presses `key`. The autopilot is as it was where the key is refused.
    pub(in crate::suite) fn press(
        &mut self,
        key: AfcsKey,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if self.press_afcs(key)?.fly_missed {
            self.go_missed(db, beside);
        }
        Ok(())
    }

    /// Presses `key` for what it does to the autopilot alone.
    pub(in crate::suite) fn press_afcs(&mut self, key: AfcsKey) -> Result<Answer, afcs::Refusal> {
        let inputs = self.inputs(self.afcs.now());
        let before = self.afcs.shown();
        let answer = self.afcs.press(self.meant_by(key, &inputs), &inputs)?;
        self.tell_what_let_go(&before);
        Ok(answer)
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
