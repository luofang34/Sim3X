//! Holds that the crew makes, at a waypoint of the plan or at the end of a direct course:
//! navigator's guide, "Hold at Waypoint" and "Direct-To a User-Defined Hold". Each is a leg behind
//! the one to its waypoint, goes with that, and is flown until the crew leaves it.

use serde::{Deserialize, Serialize};

use crate::legs::{Begin, Leg, Length, Segment, Side};
use crate::navdata::{NavDb, NavPoint};
use crate::refusal::{PlanRefusal, Refusal};
use crate::sensed::GpsFix;

use super::command::Here;
use super::leg::fix_of;
use super::plan::is_at;
use super::{Aboard, ActiveLeg, FlightPlan, LegKind, Navigation, PlanLeg, PointOrigin};

/// A holding pattern as the crew enters it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CrewHold {
    /// The course along which the aircraft comes to the fix, degrees magnetic.
    pub inbound_deg: f64,
    /// The way its turns go.
    pub turn: Side,
    /// How long its straight parts are.
    pub length: Length,
    /// When the crew expects to be cleared on, seconds since 1970 in universal time.
    pub cleared_s: Option<f64>,
}

impl CrewHold {
    /// Its values are such that it can be flown.
    pub(super) fn is_sound(&self) -> bool {
        let is_long = match self.length {
            Length::Time(value) | Length::Distance(value) => value > 0.0,
        };
        let is_known = self.cleared_s.is_none_or(f64::is_finite);
        is_long && is_known && self.inbound_deg.is_finite()
    }

    fn at(self, point: NavPoint, variation_deg: f64) -> Result<PlanLeg, Refusal> {
        let inbound_deg = crate::earth::wrap_360(self.inbound_deg + variation_deg);
        let leg = Leg::hold(fix_of(&point), inbound_deg, self.turn, self.length);
        let hold = PlanLeg::held(leg, point, self.cleared_s);
        if self.is_sound() && hold.is_sound() {
            Ok(hold)
        } else {
            Err(Refusal::ValueOutOfRange)
        }
    }
}

impl PlanLeg {
    /// It is a hold that the crew has made, and not one of a procedure.
    #[must_use]
    pub fn is_crew_hold(&self) -> bool {
        self.is_hold() && self.origin == PointOrigin::Pilot
    }
}

/// Outbound progress of the active holding pattern (190-01004-03 Rev. P, sec. 6.7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HoldOutbound {
    /// Timed holding leg, target duration in seconds.
    Time {
        /// True while flying the outbound portion before turning inbound.
        is_outbound: bool,
        /// Target outbound duration, seconds.
        target_s: f64,
    },
    /// Distance-based holding leg, nautical miles.
    Distance {
        /// True while flying the outbound portion before turning inbound.
        is_outbound: bool,
        /// Distance flown along the outbound straight leg so far, nautical miles.
        flown_nm: f64,
        /// Target outbound leg length, nautical miles.
        target_nm: f64,
    },
}

impl Navigation {
    /// Whether a direct-to hold is waiting at the end of the active direct-to leg.
    #[must_use]
    pub const fn has_pending_hold(&self) -> bool {
        self.holds_there.is_some()
    }

    /// Outbound timing or distance state while actively flying a holding pattern (sec. 6.7).
    #[must_use]
    pub fn hold_outbound(&self, fix: Option<&GpsFix>) -> Option<HoldOutbound> {
        let leg = &self.leg.as_ref()?.to;
        let Length::Time(target_s) = (match leg.leg().path() {
            crate::legs::Path::Hold { length, .. } => *length,
            _ => return None,
        }) else {
            let crate::legs::Path::Hold {
                length: Length::Distance(target_nm),
                ..
            } = leg.leg().path()
            else {
                return None;
            };
            let flown = self.flown.as_ref().filter(|flown| flown.is_holding())?;
            let is_outbound = !flown.is_turning_back();
            let flown_nm = match (is_outbound, flown.piece(), fix) {
                (true, Some(Segment::Line { .. }), Some(fix)) => flown
                    .located(fix.at)
                    .map_or(0.0, |located| located.along_nm.max(0.0)),
                _ => 0.0,
            };
            return Some(HoldOutbound::Distance {
                is_outbound,
                flown_nm,
                target_nm: *target_nm,
            });
        };
        let flown = self.flown.as_ref().filter(|flown| flown.is_holding())?;
        Some(HoldOutbound::Time {
            is_outbound: !flown.is_turning_back(),
            target_s,
        })
    }

    /// The way round the hold `how` at `point`, alone and as this unit would fly it. Nobody flies
    /// it.
    ///
    /// # Errors
    ///
    /// Why nobody can fly it.
    pub fn round_hold(
        &self,
        point: NavPoint,
        how: CrewHold,
        db: &dyn NavDb,
    ) -> Result<Self, Refusal> {
        let mut way = self.emptied();
        way.plan.legs.push(PlanLeg::to(point));
        way.plan.hold_at(0, how, db)?;
        Ok(way)
    }
}

impl FlightPlan {
    /// Lets the aircraft hold at the waypoint that the leg `index` ends at, or changes the hold
    /// the crew has made there.
    pub(super) fn hold_at(
        &mut self,
        index: usize,
        how: CrewHold,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let leg = self.legs.get(index).ok_or(Refusal::NoSuchWaypoint)?;
        let is_changed = leg.is_crew_hold();
        if leg.is_hold() && !is_changed {
            return Err(PlanRefusal::PartOfApproach.into());
        }
        let point = leg.ends_at().ok_or(Refusal::NoSuchWaypoint)?.clone();
        let hold = how.at(point.clone(), db.variation_deg(point.at))?;
        let place = index + usize::from(!is_changed);
        match self.legs.get_mut(place).filter(|leg| leg.is_crew_hold()) {
            Some(old) => *old = hold,
            None => {
                self.keep_approach_whole(place)?;
                self.legs.insert(place, hold);
            }
        }
        Ok(())
    }

    /// The place for something that is put before the leg `index`: a waypoint and its hold are
    /// not parted.
    pub(super) fn behind_hold(&self, index: usize) -> usize {
        let is_hold = self.legs.get(index).is_some_and(PlanLeg::is_crew_hold);
        index.saturating_add(usize::from(is_hold))
    }

    /// Takes out the holds of the crew whose waypoint is no longer before them.
    pub(super) fn drop_loose_holds(&mut self) {
        let mut before: Option<NavPoint> = None;
        self.legs.retain(|leg| {
            let is_there = |fix: &NavPoint| leg.point().is_some_and(|point| is_at(point, fix));
            let stays = !leg.is_crew_hold() || before.as_ref().is_some_and(is_there);
            if stays {
                before = leg.ends_at().cloned();
            }
            stays
        });
    }

    /// Moves the waypoint at `from`, with its hold, to the place `to` among the others.
    pub(super) fn move_waypoint(&mut self, from: usize, to: usize) -> Result<(), Refusal> {
        let has_hold = self.behind_hold(from + 1) > from + 1;
        let leg = self.legs.remove(from);
        let hold = has_hold.then(|| self.legs.remove(from));
        let to = to - usize::from(has_hold && to > from);
        let to = self.behind_hold(to.min(self.legs.len()));
        self.keep_approach_whole(to)?;
        self.legs.splice(to..to, core::iter::once(leg).chain(hold));
        Ok(())
    }
}

impl Navigation {
    /// Flies direct to `point` and holds there. A waypoint of the plan has the hold from then on,
    /// and the plan goes on behind it.
    pub(super) fn direct_to_hold(
        &mut self,
        point: NavPoint,
        course: Option<f64>,
        how: CrewHold,
        here: Here,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        if !self.flies_procedures {
            return Err(PlanRefusal::NavigatorOnly.into());
        }
        if let Some(index) = self.place_of(&point) {
            self.plan.hold_at(index, how, db)?;
            self.plan.checked()?;
            return self.direct_to(point, course, here);
        }
        let hold = how.at(point.clone(), db.variation_deg(point.at))?;
        self.direct_to(point, course, here)?;
        self.holds_there = Some(hold);
        Ok(())
    }

    /// Goes over from a course direct to a point outside the plan into the hold there, come to
    /// by `begin`. Says whether there is one.
    pub(super) fn hold_there(
        &mut self,
        begin: Option<Begin>,
        (fix, aboard): (&GpsFix, Aboard<'_>),
    ) -> bool {
        let Some(hold) = self.holds_there.take() else {
            return false;
        };
        self.begin(ActiveLeg {
            kind: LegKind::DirectTo,
            from: None,
            from_ident: alloc::string::String::new(),
            to: hold,
        });
        if let Some(begin) = begin {
            self.take_up(&begin, &self.pace(fix, aboard));
        }
        true
    }

    /// The time has come at which the crew expected to be cleared on from a hold it has made and
    /// that is flown or lies ahead.
    pub(super) fn is_clearance_due(&self, utc_s: Option<f64>) -> bool {
        let active = self.leg.iter().map(|leg| &leg.to);
        let mut ahead = active.chain(self.ahead()).chain(&self.holds_there);
        let is_due = |leg: &PlanLeg| {
            let due = leg.cleared_s().zip(utc_s);
            due.is_some_and(|(cleared_s, now_s)| now_s >= cleared_s)
        };
        ahead.any(is_due)
    }
}
