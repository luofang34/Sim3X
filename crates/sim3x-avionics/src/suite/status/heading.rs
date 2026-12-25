//! The heading near iron.

use serde::{Deserialize, Serialize};

use crate::sensed::{Attitude, Fault, FaultKind, Sensed, Unit};

/// An aircraft on its wheels that turns, rolls and pitches slower than this stands still,
/// degrees per second.
const STILL_DPS: f64 = 1.0;
/// One that rolls and turns slower than this goes straight on, degrees per second.
const STRAIGHT_DPS: f64 = 2.5;
/// How long it takes to tell a push from the shaking of an engine, seconds.
const PUSH_TAU_S: f64 = 0.5;

/// What the attitude reference remembers for the time in which the magnetometer cannot be
/// trusted.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub(super) struct DisturbedHeading {
    /// The heading the aircraft stands on or rolls along, as far as anything vouches for it.
    held_deg: Option<f64>,
    /// Pitch and bank as they have been of late, degrees.
    leans_deg: Option<[f64; 2]>,
    /// The aircraft was rolling when the satellites last told.
    rolls: bool,
}

impl DisturbedHeading {
    /// Near iron an aircraft that stands still keeps the heading it stands on. One that is
    /// turned or shaken where it stands has none. One that rolls straight on is helped by the
    /// track of the satellites, and in flight the magnetometer is believed, with a doubt.
    pub(super) fn step(&mut self, sensed: &mut Sensed, dt_s: f64) {
        let disturbed = Fault {
            unit: Unit::Adahrs,
            kind: FaultKind::MagneticAnomaly,
        };
        let disturbed = sensed.faults.contains(&disturbed);
        if sensed.gps.is_some() || !sensed.on_ground {
            self.rolls = !sensed.stands();
        }
        let led = sensed.gps.is_some_and(|fix| !fix.integrity_lost);
        let Some(attitude) = &mut sensed.attitude else {
            (self.held_deg, self.leans_deg) = (None, None);
            return;
        };
        let is_shaken = self.is_shaken(attitude, dt_s);
        if !disturbed {
            self.held_deg = attitude.heading_deg;
            return;
        }
        let turns_dps = attitude.turn_rate_dps.abs();
        let measured = attitude.heading_deg;
        attitude.heading_deg = if !sensed.on_ground {
            self.held_deg = measured;
            measured
        } else if self.rolls {
            self.held_deg = measured.filter(|_| led && turns_dps < STRAIGHT_DPS);
            self.held_deg
        } else if turns_dps >= STILL_DPS {
            self.held_deg = None;
            None
        } else {
            // Shaking does not turn it, so what it stands on is not forgotten.
            self.held_deg = measured.map(|now| self.held_deg.unwrap_or(now));
            self.held_deg.filter(|_| !is_shaken)
        };
        attitude.heading_doubtful = attitude.heading_deg.is_some();
    }

    /// Whether the aircraft is pushed about, so that it pitches or rolls.
    fn is_shaken(&mut self, attitude: &Attitude, dt_s: f64) -> bool {
        let now = [attitude.pitch_deg, attitude.roll_deg];
        let leans = self.leans_deg.get_or_insert(now);
        let mut shaken = false;
        for (lean, now) in leans.iter_mut().zip(now) {
            let away = now - *lean;
            shaken |= away.abs() > STILL_DPS * PUSH_TAU_S;
            *lean += away * dt_s / (PUSH_TAU_S + dt_s);
        }
        shaken
    }
}
