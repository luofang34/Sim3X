//! The descent of the plan: when there is one to fly, and what its key does.

use crate::refusal::{DirectorRefusal, Refusal};
use crate::suite::fms::PlanSource;
use crate::suite::nav::SourceKind;
use crate::suite::vnav::{FULL_SCALE_FT, VnavPath};

use super::capture::HOLD_WITHIN_FT;
use super::laws::{AirState, State};
use super::{Afcs, ArmedDescent, Lateral, Situation, Vertical};

/// The selected altitude must be this far below for a descent to be captured, feet.
const ROOM_FT: f64 = 75.0;
/// A descent is given up this far from its path while the aircraft is too fast, feet.
const LOST_FT: f64 = 200.0;

/// What the key answers, and what that is the answer to.
type Line = (DirectorRefusal, fn(&Situation<'_>) -> bool);

/// What there is no vertical navigation with, by the note in the autopilot's supplement
/// (section 4, "Vertical navigation"). A descent is neither armed nor captured nor flown
/// with any of these.
///
/// Three more lines of the note are asked for where they matter: a descent needs a waypoint
/// with an altitude ahead ([`is_ahead`]), it is not armed on the path of an approach, and it
/// waits for a selected altitude below the aircraft.
const BARRED: [Line; 6] = [
    (DirectorRefusal::OnGround, |now| now.sensed.on_ground),
    (DirectorRefusal::SourceNotGps, |now| {
        now.nav.cdi.kind != SourceKind::Gps
    }),
    (DirectorRefusal::CourseHeld, |now| {
        now.fms.obs_deg().is_some()
    }),
    (DirectorRefusal::PastFinalFix, |now| {
        now.fms.past_final_fix()
    }),
    (DirectorRefusal::DeadReckoning, |now| {
        leads(now) && now.sensed.navigator.dead_reckoning
    }),
    (DirectorRefusal::ParallelTrack, |now| {
        leads(now) && now.sensed.navigator.parallel_track
    }),
];

/// The plan that is flown is that of the external navigator.
fn leads(now: &Situation<'_>) -> bool {
    now.fms.source == PlanSource::Navigator
}

fn barred(situation: &Situation<'_>) -> Option<DirectorRefusal> {
    let mut lines = BARRED.iter();
    let line = lines.find(|(_, holds)| holds(situation));
    line.map(|(why, _)| *why)
}

/// The descent may be armed: there is one ahead, and nothing says that its end has been
/// passed. The navigator's path comes back once the aircraft is within its limits again.
pub(super) fn is_ahead(situation: &Situation<'_>) -> bool {
    let vnav = situation.vnav;
    let ahead = vnav.path.is_some() || vnav.limit.is_some() || situation.fms.guidance.is_none();
    vnav.profile.is_some() && ahead && barred(situation).is_none()
}

/// The lateral mode the descent is flown with, where it needs one: that of the external
/// navigator's plan follows its course, one of the display's own plan goes with any.
pub(super) fn course(situation: &Situation<'_>) -> Option<Lateral> {
    leads(situation).then_some(Lateral::Gps)
}

impl Afcs {
    /// Arms the descent, which is captured where it begins.
    pub(super) fn descend(
        &mut self,
        situation: &Situation<'_>,
        state: &State,
    ) -> Result<(), Refusal> {
        if self.vertical == Vertical::Profile {
            self.select_vertical(Vertical::Pitch, state);
            return Ok(());
        }
        if self.descent_armed.take().is_some() {
            return Ok(());
        }
        if self.vertical.is_approach_path() {
            return Err(DirectorRefusal::OnApproachPath.into());
        }
        if situation.vnav.profile.is_none() {
            return Err(Refusal::NoVerticalProfile);
        }
        if let Some(why) = barred(situation) {
            return Err(why.into());
        }
        if situation.vnav.limit.is_some() {
            return Err(DirectorRefusal::NoVerticalPath.into());
        }
        situation.vnav.path.ok_or(Refusal::NoVerticalProfile)?;
        // A course that is only armed does not lead along the descent yet.
        if course(situation).is_some_and(|course| self.lateral != course) {
            return Err(DirectorRefusal::NotOnGps.into());
        }
        self.turn_on(state);
        self.descent_armed = Some(ArmedDescent::InScale);
        self.flashing.lost_vertical = None;
        Ok(())
    }

    /// The descent being flown can still be followed. The selected altitude is where it ends
    /// at the latest, so one that is not below the aircraft any more ends it.
    pub(super) fn follows_descent(&self, situation: &Situation<'_>, air: &AirState) -> bool {
        let far = |path: VnavPath| path.above_ft.is_some_and(|above| above.abs() > LOST_FT);
        let strays = situation.vnav.path.is_some_and(far);
        let hurried = self.is_too_fast(situation, Some(air));
        let ends_above = situation.selected_ft >= air.altitude_ft;
        situation.vnav.following()
            && barred(situation).is_none()
            && !ends_above
            && !(hurried && strays)
    }

    /// The aircraft may begin to follow the armed descent.
    pub(super) fn meets_descent(&mut self, situation: &Situation<'_>, air: &AirState) -> bool {
        let along = course(situation).is_none_or(|course| self.lateral == course);
        // Near its end the deviation is no longer shown, and there is nothing to follow.
        let above_ft = situation.vnav.path.and_then(|path| path.shown_above_ft());
        let (Some(armed), Some(above), true) = (self.descent_armed, above_ft, along) else {
            return false;
        };
        let on_path = above.abs() < HOLD_WITHIN_FT;
        let met = match armed {
            ArmedDescent::InScale => on_path || (0.0..=FULL_SCALE_FT).contains(&above),
            ArmedDescent::Crossing => on_path,
            ArmedDescent::Interrupted => {
                if !on_path {
                    self.descent_armed = Some(ArmedDescent::Crossing);
                }
                false
            }
        };
        met && has_room(situation, air)
    }

    /// The armed descent begins within a minute or has begun, and cannot be captured before
    /// the crew selects a lower altitude.
    pub(in crate::suite) fn waits_for_lower_altitude(&self, situation: &Situation<'_>) -> bool {
        let Some((air, path)) = situation.air().zip(situation.vnav.path) else {
            return false;
        };
        let leads_down = path.above_ft.is_some() && path.target_ft < air.altitude_ft;
        self.descent_armed.is_some() && leads_down && !has_room(situation, &air)
    }
}

/// The selected altitude is far enough below for a descent to be captured.
fn has_room(situation: &Situation<'_>, air: &AirState) -> bool {
    air.altitude_ft - situation.selected_ft >= ROOM_FT
}
