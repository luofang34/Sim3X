//! Where the external navigator reckons it is without a position: navigator's guide, "Dead
//! Reckoning". Only its own crew is shown that: whatever it gives to others stays away.

use serde::{Deserialize, Serialize};

use crate::earth::LatLon;
use crate::sensed::GpsFix;

use super::guidance::Habits;
use super::{FlightPhase, Navigation};

/// The last position it had.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LastKnown {
    fix: GpsFix,
    uptime_s: f64,
}

/// Where it reckons it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Reckoned {
    /// There.
    pub at: LatLon,
    /// How far it is from there to the active waypoint, nautical miles.
    pub distance_nm: Option<f64>,
    /// The true bearing of that, degrees.
    pub bearing_deg: Option<f64>,
}

impl LastKnown {
    /// Straight on from there as fast as before.
    fn at(&self, uptime_s: f64) -> GpsFix {
        let hours = (uptime_s - self.uptime_s).max(0.0) / 3_600.0;
        let gone_nm = self.fix.ground_speed_kt * hours;
        GpsFix {
            at: self.fix.at.moved(self.fix.track_deg, gone_nm),
            ..self.fix
        }
    }
}

impl Navigation {
    /// Where the aircraft may be without a `fix`, along an active plan between the terminal
    /// areas. Once that has ended it does not begin again before there has been a position.
    pub(super) fn reckon(
        &self,
        last: &mut Option<LastKnown>,
        (fix, uptime_s): (Option<GpsFix>, f64),
        habits: Habits,
    ) -> Option<Reckoned> {
        if let Some(fix) = fix {
            *last = Some(LastKnown { fix, uptime_s });
            return None;
        }
        let to = self.leg.as_ref().map(|leg| leg.to.place());
        let there = last.map(|last| last.at(uptime_s)).filter(|there| {
            let phase = self.phase(there, habits);
            let is_between = matches!(phase, FlightPhase::Enroute | FlightPhase::Oceanic);
            to.is_some() && is_between
        });
        if there.is_none() {
            *last = None;
        }
        there.map(|there| Reckoned {
            at: there.at,
            distance_nm: to.flatten().map(|to| there.at.distance_nm(to)),
            bearing_deg: to.flatten().map(|to| there.at.course_deg(to)),
        })
    }
}
