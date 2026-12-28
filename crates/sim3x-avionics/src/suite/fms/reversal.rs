//! The course reversal on the way in to a final course, a hold or a procedure turn: it is flown
//! before anything leads down that course, unless the crew flies past it.

use crate::earth::{LatLon, wrap_180};
use crate::legs::{End, Pace, Path};
use crate::navdata::FixRole;
use crate::refusal::{PlanRefusal, Refusal};
use crate::sensed::GpsFix;

use super::command::Here;
use super::plan::is_at;
use super::scale::{TOWARD_FINAL_DEG, WidestScale};
use super::{Navigation, PlanLeg};

/// Farther beyond the fix of a reversal than its turns can lead by this, the aircraft flies
/// down the final course, nautical miles. No document gives a figure.
const BEYOND_TURNS_NM: f64 = 0.5;

impl PlanLeg {
    /// It leads round to a course from the other side.
    pub(super) const fn turns_round(&self) -> bool {
        matches!(self.leg().path(), Path::Hold { .. } | Path::Reversal { .. })
    }
}

impl Navigation {
    /// A course reversal is still to be flown before the end of the active leg of the plan, or
    /// is flown and has not turned inbound yet. The final course that begins at the same fix
    /// leads nowhere until then.
    pub(super) fn is_before_reversal(&self) -> bool {
        let Some(active) = &self.leg else {
            return false;
        };
        if active.to.turns_round() {
            return !self.is_turning_back();
        }
        let index = self.active_index().filter(|_| !self.on_vectors());
        index.is_some_and(|index| self.turns_round_at(index))
    }

    fn turns_round_at(&self, index: usize) -> bool {
        self.plan.legs.get(index).is_some_and(PlanLeg::turns_round)
    }

    /// The first leg that ends ahead on the final course, for an aircraft that flies down that
    /// course beyond a reversal it has not flown: the crew met the course by hand or along the
    /// localizer, and the plan would wait at the reversal for ever. That the plan follows is
    /// assumed.
    pub(super) fn leg_joined(&self, fix: &GpsFix, pace: &Pace) -> Option<usize> {
        let path = self.final_path?;
        let active = self.active_index()?;
        let mut places = [Some(active), self.next_index()].into_iter().flatten();
        let reversal = places.find(|index| self.turns_round_at(*index))?;
        let out_nm = |at: LatLon| path.out_nm(at);
        let here_nm = out_nm(fix.at);
        let turned_nm = 2.0 * pace.radius_nm() + BEYOND_TURNS_NM;
        let begins = self.plan.legs.get(reversal)?.leg().fix()?.at;
        let is_beyond = here_nm > 0.0 && out_nm(begins) - here_nm > turned_nm;
        let across_nm = fix.at.about(path.end, path.course_deg).across_nm;
        let is_along = across_nm.abs() <= WidestScale::Approach.nm()
            && wrap_180(fix.track_deg - path.course_deg).abs() <= TOWARD_FINAL_DEG;
        if !is_beyond || !is_along {
            return None;
        }
        let behind = self.plan.legs.iter().enumerate().skip(reversal + 1);
        let mut inbound = behind.take_while(|(_, leg)| !leg.role().is_missed());
        let is_ahead = |leg: &PlanLeg| leg.place().is_some_and(|end| out_nm(end) < here_nm);
        inbound
            .find(|(_, leg)| is_ahead(leg))
            .map(|(index, _)| index)
    }

    /// The hold on the way in to the approach being flown that the crew may leave out: one that
    /// is flown round once, and has not been begun. Whether it is required the chart tells the
    /// crew; no database does.
    #[must_use]
    pub fn hold_ahead(&self) -> Option<&PlanLeg> {
        self.plan.legs.get(self.hold_place()?)
    }

    fn hold_place(&self) -> Option<usize> {
        let active = self.active_index().filter(|_| self.approach_active())?;
        let is_past = self.is_holding() || self.on_vectors();
        let ahead = self.plan.legs.iter().enumerate();
        let mut ahead = ahead
            .skip(active + usize::from(is_past))
            .take_while(|(_, leg)| !leg.role().is_missed());
        ahead
            .find(|(_, leg)| leg.is_hold() && *leg.leg().end() == End::Fix)
            .map(|(index, _)| index)
    }

    /// Takes the hold ahead out of the plan, which is flown straight on from its fix then. It
    /// comes back when the approach is loaded again.
    pub(super) fn skip_hold(&mut self, here: Here) -> Result<(), Refusal> {
        let place = self.hold_place().ok_or(PlanRefusal::NoHoldAhead)?;
        let active = self.active_index();
        let hold = self.plan.legs.get(place).ok_or(PlanRefusal::NoHoldAhead)?;
        let to_fix = hold.straight().ok_or(PlanRefusal::NoHoldAhead)?;
        let is_there = |leg: &PlanLeg| {
            let ends = leg.ends_at().zip(to_fix.point());
            ends.is_some_and(|(a, b)| is_at(a, b))
        };
        let before = place.checked_sub(1);
        let way_in = before.filter(|before| self.plan.legs.get(*before).is_some_and(is_there));
        let now = match way_in {
            Some(before) => {
                self.plan.legs.remove(place);
                if let Some(leg) = self.plan.legs.get_mut(before)
                    && to_fix.role() == FixRole::Final
                {
                    leg.serve_as(FixRole::Final);
                }
                before
            }
            None => {
                if let Some(leg) = self.plan.legs.get_mut(place) {
                    *leg = to_fix.clone();
                }
                place
            }
        };
        match active {
            Some(active) if active == place => {
                if let Some(at) = self.leg.as_ref().and_then(|leg| leg.from).or(here.at) {
                    self.fly_direct_to_leg(now, at);
                }
            }
            Some(active) => self.follow_edit(active),
            None => {}
        }
        Ok(())
    }
}
