//! An aircraft on the line of its plan, and how one leg is taken up behind the other.

use libm::tan;

use crate::aircraft::AutopilotLimits;
use crate::earth::{LatLon, wrap_180};
use crate::legs::{Begin, Flown, Leg, Moving, Pace, Pair, Turning, Wind};
use crate::navdata::FixRole;
use crate::sensed::{Attitude, GpsFix};
use crate::suite::afcs::{Followed, plan_bank_deg};
use crate::suite::flight::FlightData;

use super::{ActiveLeg, Navigation, PlanLeg, Sequence, Transition};

/// Slower than this turns are planned as for this, knots.
const SLOWEST_KT: f64 = 40.0;
/// Below this ground speed the climb over a mile says nothing, knots.
const CLIMBS_FROM_KT: f64 = 40.0;
/// Legs this short have no course of their own, nautical miles.
const NO_LENGTH_NM: f64 = 0.01;
/// A corner is never cut as if it turned farther than this, degrees.
const MOST_CORNER_DEG: f64 = 150.0;
/// How a navigator plans turns that flies them as they are published, with the bank its guide
/// calls nominal ([`plan_bank_deg`]).
const CURVED: Turning = Turning {
    bank_deg: 15.0,
    steep_deg: 30.0,
    margin_deg: 3.0,
    most_deg: 120.0,
    most_nm: f64::MAX,
    join_deg: 45.0,
};
/// How one does whose plan is a row of straight lines: it cuts no corner, and goes over to
/// the next line in time to turn onto it.
const STRAIGHT: Turning = Turning {
    bank_deg: 20.0,
    steep_deg: 20.0,
    margin_deg: 3.0,
    most_deg: 0.0,
    most_nm: 5.0,
    join_deg: 45.0,
};

/// What the navigators know of the aircraft beside its position.
#[derive(Debug, Clone, Copy)]
pub(in crate::suite) struct Aboard<'a> {
    pub(in crate::suite) flight: &'a FlightData,
    pub(in crate::suite) autopilot: &'a AutopilotLimits,
    /// Its true heading, degrees.
    pub(in crate::suite) heading_deg: Option<f64>,
}

impl<'a> Aboard<'a> {
    pub(in crate::suite) fn of(
        flight: &'a FlightData,
        autopilot: &'a AutopilotLimits,
        attitude: Option<Attitude>,
    ) -> Self {
        let magnetic_deg = attitude.and_then(|attitude| attitude.heading_deg);
        Self {
            flight,
            autopilot,
            heading_deg: magnetic_deg.map(|deg| deg + flight.variation_deg),
        }
    }
}

impl ActiveLeg {
    /// How its line is come to: at its beginning, wherever the aircraft is. None where that
    /// is not known before it is flown.
    fn beginning(&self) -> Option<Begin> {
        let from = self.from?;
        let has_line = from.distance_nm(self.to.place()?) >= NO_LENGTH_NM;
        let course_deg = self.to.figures(Some(from), true).course_deg?;
        has_line.then(|| Begin {
            fix: Some(from),
            ..Begin::from(from, course_deg)
        })
    }
}

impl Navigation {
    /// The turns between the legs are lines of the plan too. A receiver that flies no
    /// procedures goes along straight lines from point to point.
    const fn turning(&self) -> Turning {
        if self.flies_procedures {
            CURVED
        } else {
            STRAIGHT
        }
    }

    /// The leg that is flown after the active one.
    pub(in crate::suite) fn next_leg(&self) -> Option<PlanLeg> {
        self.leg_at(self.next_index()?)
    }

    /// The active leg is over at the missed approach point, where the plan waits.
    pub(super) fn waits_at_end(&self) -> bool {
        let role = self.leg.as_ref().map(|leg| leg.to.role());
        role == Some(FixRole::MissedApproachPoint)
    }

    /// How fast the active leg is flown, and how steeply it may be.
    pub(super) fn pace(&self, fix: &GpsFix, aboard: Aboard<'_>) -> Pace {
        let ground_kt = fix.ground_speed_kt;
        let measured = aboard.flight.tas_kt.zip(aboard.flight.wind);
        let (airspeed_kt, wind) = measured.map_or_else(
            || (ground_kt, Wind::default()),
            |(tas_kt, wind)| {
                let wind = Wind {
                    from_deg: wind.from_deg(),
                    kt: wind.speed_kt(),
                };
                (tas_kt, wind)
            },
        );
        Pace {
            wind,
            climb_ft_nm: fix.vertical_fpm * 60.0 / ground_kt.max(CLIMBS_FROM_KT),
            ..self.pace_at(airspeed_kt.max(SLOWEST_KT), aboard)
        }
    }

    /// How steeply the active leg may be flown at `airspeed_kt`, in level flight without
    /// wind.
    pub(super) fn pace_at(&self, airspeed_kt: f64, aboard: Aboard<'_>) -> Pace {
        let followed = Followed {
            source: self.source,
            tas_kt: airspeed_kt,
        };
        Pace {
            airspeed_kt,
            wind: Wind::default(),
            climb_ft_nm: 0.0,
            limit_deg: plan_bank_deg(followed, aboard.autopilot),
            turning: self.turning(),
        }
    }

    /// The active leg, and the one the line leads into behind it.
    fn legs(&self) -> Option<(Leg, Option<Leg>)> {
        let leg = self.leg.as_ref()?.to.leg().clone();
        let goes_on = !self.waits_at_end() && self.sequence != Sequence::Stopped;
        let next = self.next_leg().filter(|_| goes_on);
        Some((leg, next.map(|next| next.leg().clone())))
    }

    /// Follows the aircraft along the active leg, which is taken up first if it is not yet.
    /// Nothing farther off than `near_nm` is flown past. How the next leg is come to, once
    /// this one is over.
    pub(super) fn follow(
        &mut self,
        fix: &GpsFix,
        aboard: Aboard<'_>,
        near_nm: f64,
    ) -> Option<Begin> {
        let moving = Moving {
            at: fix.at,
            track_deg: fix.track_deg,
            heading_deg: aboard.heading_deg,
            altitude_ft: aboard.flight.altitude_ft,
            pace: self.pace(fix, aboard),
            near_nm,
        };
        let begin = self.leg.as_ref()?.beginning();
        self.take_up(&begin.unwrap_or_else(|| moving.here()), &moving.pace);
        let (leg, next) = self.legs()?;
        let pair = Pair {
            leg: &leg,
            next: next.as_ref(),
        };
        let flown = self.flown.as_mut()?;
        if core::mem::take(&mut self.leaves_hold) {
            flown.leave_hold(&leg, &moving);
        }
        flown.keep_holding(self.sequence == Sequence::Stopped);
        flown.step(pair, &moving)
    }

    /// Takes up the active leg by `begin`, if it is not flown yet.
    fn take_up(&mut self, begin: &Begin, pace: &Pace) {
        let Some((leg, next)) = self.legs().filter(|_| self.flown.is_none()) else {
            return;
        };
        let pair = Pair {
            leg: &leg,
            next: next.as_ref(),
        };
        self.flown = Flown::take_up(pair, begin, pace);
    }

    /// Goes on along the plan's leg `index`, come to by `begin`.
    pub(super) fn go_on(
        &mut self,
        index: usize,
        begin: Option<Begin>,
        (fix, aboard): (&GpsFix, Aboard<'_>),
    ) {
        self.fly_leg(index, Some(fix.at));
        if let Some(begin) = begin {
            self.take_up(&begin, &self.pace(fix, aboard));
        }
    }

    /// Nautical miles before the end of the active leg the next one is gone over to.
    pub(super) fn lead_nm(
        &self,
        transition: Transition,
        (fix, aboard): (&GpsFix, Aboard<'_>),
    ) -> f64 {
        match transition {
            _ if self.waits_at_end() => 0.0,
            Transition::Distance(nm) => nm,
            Transition::Auto if self.flies_procedures => 0.0,
            Transition::Auto => self.turn_deg(fix.at).map_or(0.0, |turn_deg| {
                let pace = self.pace(fix, aboard);
                let half = (turn_deg.abs().min(MOST_CORNER_DEG) / 2.0).to_radians();
                (pace.radius_nm() * tan(half)).min(pace.turning.most_nm)
            }),
        }
    }

    /// How far the course turns at the end of the active leg, degrees.
    fn turn_deg(&self, here: LatLon) -> Option<f64> {
        let to = self.leg.as_ref()?.to.place();
        let next = self.next_leg()?.figures(to, true).course_deg?;
        let course = self.flown.as_ref()?.shown_deg(here)?;
        Some(wrap_180(next - course))
    }
}
