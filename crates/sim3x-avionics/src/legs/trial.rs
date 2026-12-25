//! An aircraft to try legs with: a point that banks, rolls no faster than an aircraft, and is
//! carried by the wind. And a navigator that flies one leg after the other.

use core::ops::{Deref, DerefMut};

use libm::{atan, atan2, cos, sin, sqrt, tan};

use crate::earth::{LatLon, METRES_PER_NM, wrap_180, wrap_360};

use super::{Begin, Flown, Leg, Located, Moving, Pace, Pair, Side, Steer, Turning, Wind};

/// Metres in a second, for one knot.
const MPS_PER_KT: f64 = METRES_PER_NM / 3_600.0;
/// Gravity, metres in a second squared.
const GRAVITY: f64 = 9.806_65;
/// It rolls no faster, degrees in a second.
const ROLL_DEG_S: f64 = 8.0;
/// It banks no farther, degrees.
pub const MOST_BANK_DEG: f64 = 25.0;

/// The aircraft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trial {
    /// Where it is.
    pub at: LatLon,
    /// Its true heading, degrees.
    pub heading_deg: f64,
    /// Its bank, degrees, positive to the right.
    pub bank_deg: f64,
    /// True airspeed, knots.
    pub airspeed_kt: f64,
    /// The wind.
    pub wind: Wind,
    /// Above mean sea level, feet.
    pub altitude_ft: f64,
    /// How fast it climbs, feet in a minute.
    pub climb_fpm: f64,
}

impl Trial {
    /// Level at `at` on the true track `track_deg`.
    #[must_use]
    pub fn new(at: LatLon, track_deg: f64, airspeed_kt: f64, wind: Wind) -> Self {
        let still = Self {
            at,
            heading_deg: track_deg,
            bank_deg: 0.0,
            airspeed_kt,
            wind,
            altitude_ft: 0.0,
            climb_fpm: 0.0,
        };
        let turning = Turning {
            bank_deg: 15.0,
            steep_deg: 15.0,
            margin_deg: 0.0,
            most_deg: 0.0,
            most_nm: 0.0,
            join_deg: 0.0,
        };
        Self {
            heading_deg: still.pace(turning).heading_deg(track_deg),
            ..still
        }
    }

    fn pace(&self, turning: Turning) -> Pace {
        Pace {
            airspeed_kt: self.airspeed_kt,
            wind: self.wind,
            climb_ft_nm: self.climb_fpm * 60.0 / self.airspeed_kt,
            limit_deg: MOST_BANK_DEG,
            turning,
        }
    }

    /// What its navigator knows of it, when turns are planned by `turning`.
    #[must_use]
    pub fn moving(&self, turning: Turning) -> Moving {
        let (north, east) = self.velocity_kt();
        Moving {
            at: self.at,
            track_deg: wrap_360(atan2(east, north).to_degrees()),
            heading_deg: Some(self.heading_deg),
            altitude_ft: Some(self.altitude_ft),
            pace: self.pace(turning),
            near_nm: f64::INFINITY,
        }
    }

    /// Flies `dt_s` seconds as it is told to.
    pub fn steer(&mut self, steer: Steer, dt_s: f64) {
        match steer {
            Steer::Along(located) => self.follow(located, dt_s),
            Steer::Heading { deg, turn } => self.head(deg, turn, dt_s),
        }
    }

    fn follow(&mut self, located: Located, dt_s: f64) {
        let (north, east) = self.velocity_kt();
        let ground_kt = sqrt(north * north + east * east);
        let track_deg = atan2(east, north).to_degrees();
        // Back to the line over the way flown in ten seconds, at 45 degrees at most.
        let ahead_nm = ground_kt * 10.0 / 3_600.0;
        let back_deg = atan(located.across_nm / ahead_nm)
            .to_degrees()
            .clamp(-45.0, 45.0);
        let off_deg = wrap_180(located.course_deg - back_deg - track_deg);
        let bend = located.radius_nm.map_or(0.0, |radius_nm| {
            (ground_kt / 3_600.0 / radius_nm).to_degrees()
        });
        self.turn_at(bend + off_deg * 0.4, ground_kt, track_deg, dt_s);
        self.go_on(dt_s);
    }

    /// Turns to `turn`, where one is given, until the heading is near.
    fn head(&mut self, heading_deg: f64, turn: Option<Side>, dt_s: f64) {
        let off_deg = wrap_180(heading_deg - self.heading_deg);
        let off_deg = match turn {
            Some(side) if off_deg.abs() > 30.0 => side.sign() * 90.0,
            _ => off_deg,
        };
        // A turn at a standard rate, however far it goes.
        let off_deg = off_deg.clamp(-7.5, 7.5);
        self.turn_at(off_deg * 0.4, self.airspeed_kt, self.heading_deg, dt_s);
        self.go_on(dt_s);
    }

    /// Rolls towards the bank that turns the way at `rate_deg_s`.
    fn turn_at(&mut self, rate_deg_s: f64, speed_kt: f64, way_deg: f64, dt_s: f64) {
        let crab = (self.heading_deg - way_deg).to_radians();
        let pull = speed_kt * MPS_PER_KT * rate_deg_s.to_radians() / cos(crab).max(0.5);
        let wanted = atan(pull / GRAVITY).to_degrees();
        let wanted = wanted.clamp(-MOST_BANK_DEG, MOST_BANK_DEG);
        let most = ROLL_DEG_S * dt_s;
        self.bank_deg += (wanted - self.bank_deg).clamp(-most, most);
    }

    fn go_on(&mut self, dt_s: f64) {
        let speed = self.airspeed_kt * MPS_PER_KT;
        let rate = GRAVITY * tan(self.bank_deg.to_radians()) / speed;
        self.heading_deg = wrap_360(self.heading_deg + rate.to_degrees() * dt_s);
        let (north, east) = self.velocity_kt();
        let course = wrap_360(atan2(east, north).to_degrees());
        let way = sqrt(north * north + east * east) * dt_s / 3_600.0;
        self.at = self.at.moved(course, way);
        self.altitude_ft += self.climb_fpm * dt_s / 60.0;
    }

    /// Over the ground, knots north and east.
    fn velocity_kt(&self) -> (f64, f64) {
        let (heading, from) = (
            self.heading_deg.to_radians(),
            self.wind.from_deg.to_radians(),
        );
        (
            self.airspeed_kt * cos(heading) - self.wind.kt * cos(from),
            self.airspeed_kt * sin(heading) - self.wind.kt * sin(from),
        )
    }
}

/// A row of legs being flown, each taken up as the one before it is over.
#[derive(Debug, Clone, PartialEq)]
pub struct Tour {
    leg: usize,
    flown: Flown,
}

impl Deref for Tour {
    type Target = Flown;

    fn deref(&self) -> &Flown {
        &self.flown
    }
}

impl DerefMut for Tour {
    fn deref_mut(&mut self) -> &mut Flown {
        &mut self.flown
    }
}

fn pair(legs: &[Leg], leg: usize) -> Option<Pair<'_>> {
    Some(Pair {
        leg: legs.get(leg)?,
        next: legs.get(leg.wrapping_add(1)),
    })
}

impl Tour {
    /// Takes up the leg `leg` of `legs` by `begin`.
    #[must_use]
    pub fn take_up(legs: &[Leg], leg: usize, begin: &Begin, pace: &Pace) -> Option<Self> {
        let flown = Flown::take_up(pair(legs, leg)?, begin, pace)?;
        Some(Self { leg, flown })
    }

    /// Takes up the leg `leg` of `legs` from where the aircraft is.
    #[must_use]
    pub fn from_here(legs: &[Leg], leg: usize, moving: &Moving) -> Option<Self> {
        Self::take_up(legs, leg, &moving.here(), &moving.pace)
    }

    /// The leg that is flown.
    #[must_use]
    pub const fn leg(&self) -> usize {
        self.leg
    }

    /// Goes on to the leg the aircraft has come to.
    pub fn step(&mut self, legs: &[Leg], moving: &Moving) {
        // One leg can be shorter than the turn onto it.
        while let Some(begin) = pair(legs, self.leg).and_then(|pair| self.flown.step(pair, moving))
        {
            match Self::take_up(legs, self.leg.wrapping_add(1), &begin, &moving.pace) {
                Some(next) => *self = next,
                None => return,
            }
        }
    }

    /// What the aircraft is to follow.
    #[must_use]
    pub fn steer(&self, legs: &[Leg], at: LatLon) -> Option<Steer> {
        self.flown.steer(legs.get(self.leg)?, at)
    }

    /// The crew leaves the hold.
    pub fn leave_hold(&mut self, legs: &[Leg], moving: &Moving) -> bool {
        let leg = legs.get(self.leg);
        leg.is_some_and(|leg| self.flown.leave_hold(leg, moving))
    }

    /// The crew ends the leg: a hold at its fix, any other at once.
    pub fn go_on(&mut self, legs: &[Leg], moving: &Moving) -> bool {
        if self.leave_hold(legs, moving) {
            return true;
        }
        let next = Self::from_here(legs, self.leg.wrapping_add(1), moving);
        let is_there = next.is_some();
        if let Some(next) = next {
            *self = next;
        }
        is_there
    }

    /// Nothing but the crew ends the leg.
    #[must_use]
    pub fn waits_for_crew(&self, legs: &[Leg]) -> bool {
        let leg = legs.get(self.leg);
        leg.is_some_and(|leg| self.flown.waits_for_crew(leg))
    }
}
