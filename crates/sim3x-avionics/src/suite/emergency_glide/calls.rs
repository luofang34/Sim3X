//! What the crew hears on the way.

use libm::round;
use serde::{Deserialize, Serialize};

use crate::earth::wrap_360;
use crate::suite::alerts::{Away, Sound, WhereTo};

/// The crew is told that the airport is near this far from it, nautical miles.
const NEAR_NM: f64 = 4.0;
/// And to take over and land this far from it.
const LAND_NM: f64 = 2.0;
/// Seconds after that until the crew is told to disconnect the autopilot, and from then on
/// between two times.
const DISCONNECT_S: f64 = 10.0;
/// With more height than this left over the airport there is time to turn back to it, feet.
const TURNS_BACK_FT: f64 = 2_000.0;

/// Where the aircraft is on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Progress {
    /// It glides to an airport.
    pub(super) to: bool,
    /// How far the airport is, nautical miles, and how far to the right of the nose,
    /// degrees.
    pub(super) place: Option<(f64, f64)>,
    pub(super) above_ground_ft: Option<f64>,
    /// The autopilot flies.
    pub(super) coupled: bool,
    /// Height left over the airport, feet, while it is within reach.
    pub(super) left_ft: Option<f64>,
}

impl Progress {
    /// Where to look for the airport.
    fn where_to(&self) -> Option<WhereTo> {
        let (nm, right_deg) = self.place?;
        let hour = round(wrap_360(right_deg) / 30.0) as u8;
        Some(WhereTo {
            hour: if hour == 0 { 12 } else { hour },
            away: Away::of(nm),
        })
    }
}

/// A value on the way down past which something is said once.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
struct Mark {
    last: Option<f64>,
    said: bool,
}

impl Mark {
    /// Whether the way down to `now` has just led past `limit`.
    fn passes(&mut self, now: Option<f64>, limit: f64) -> bool {
        let Some(now) = now else { return false };
        let was = self.last.replace(now);
        let passes = !self.said && was.is_some_and(|was| was > limit) && now <= limit;
        self.said |= passes;
        passes
    }
}

/// What has been said.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub(super) struct Calls {
    near: Mark,
    land: Mark,
    /// Seconds since the crew was told to land, or later to disconnect the autopilot.
    landing_s: Option<f64>,
    /// Two thousand, one thousand and five hundred feet above the ground.
    heights: [Mark; 3],
}

impl Calls {
    /// What is said as the glide begins, and what has been said then.
    pub(super) fn beginning(progress: &Progress) -> (Self, Sound) {
        let mut calls = Self::default();
        let Some(where_to) = progress.where_to() else {
            return (calls, Sound::NoAirports);
        };
        let near = progress.place.is_some_and(|(nm, _)| nm <= LAND_NM);
        calls.landing_s = near.then_some(0.0);
        let first = if near { Sound::Land } else { Sound::AirportAt };
        (calls, first(where_to))
    }

    /// The crew was told to land: the pattern may lead away from the airport.
    pub(super) const fn is_landing(&self) -> bool {
        self.landing_s.is_some()
    }

    /// What there is to be said of the way now, whether it has been said or not.
    pub(super) fn standing(&self, progress: &Progress) -> [Option<Sound>; 2] {
        if !progress.to {
            return [Some(Sound::NoAirports), None];
        }
        let where_to = progress.where_to();
        if self.is_landing() {
            let coupled = progress.coupled.then_some(Sound::DisconnectAutopilot);
            return [where_to.map(Sound::Land), coupled];
        }
        let near = Some(Sound::ApproachingAirport);
        [where_to.map(Sound::AirportAt), near]
    }

    /// What is to be said now.
    pub(super) fn step(&mut self, progress: &Progress, dt_s: f64) -> Option<Sound> {
        if !progress.to {
            let [upper, middle, lower] = &mut self.heights;
            let height = progress.above_ground_ft;
            let passed = [
                (upper.passes(height, 2_000.0), Sound::TwoThousand),
                (middle.passes(height, 1_000.0), Sound::OneThousand),
                (lower.passes(height, 500.0), Sound::FiveHundred),
            ];
            return passed
                .into_iter()
                .find_map(|(now, sound)| now.then_some(sound));
        }
        let nm = progress.place.map(|(nm, _)| nm);
        let near = self.near.passes(nm, NEAR_NM);
        let Some(landing_s) = &mut self.landing_s else {
            if self.land.passes(nm, LAND_NM) {
                self.landing_s = Some(0.0);
                return progress.where_to().map(Sound::Land);
            }
            return near.then_some(Sound::ApproachingAirport);
        };
        *landing_s += dt_s;
        let due = *landing_s >= DISCONNECT_S && progress.coupled;
        if !due || progress.left_ft.is_some_and(|ft| ft > TURNS_BACK_FT) {
            return None;
        }
        *landing_s = 0.0;
        Some(Sound::DisconnectAutopilot)
    }
}
