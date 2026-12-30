//! Judging how threatening each aircraft around is, delegating assessment, protected-volume
//! geometry, and relative kinematics to `avionics-traffic`.

use alloc::vec::Vec;

use avionics_base::memory::Ident;
use avionics_traffic::{
    Ownship as CoreOwnship, Threat as CoreThreat, Traffic as CoreTraffic,
    TrafficTrack as CoreTrack, judge_one,
};
use serde::{Deserialize, Serialize};

use super::{Hazards, Surroundings};
use crate::sensed::{GpsFix, Traffic, TrafficService};
use crate::suite::alerts::{Alerts, Sound};
use crate::suite::settings::TrafficSetup;

/// How threatening traffic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Threat {
    /// On the ground.
    Ground,
    /// Not a threat.
    Other,
    /// Near.
    Near,
    /// Closing: look for it now.
    Alert,
}

impl From<CoreThreat> for Threat {
    fn from(value: CoreThreat) -> Self {
        match value {
            CoreThreat::Ground => Self::Ground,
            CoreThreat::Other => Self::Other,
            CoreThreat::Near => Self::Near,
            CoreThreat::Alert => Self::Alert,
        }
    }
}

impl From<Threat> for CoreThreat {
    fn from(value: Threat) -> Self {
        match value {
            Threat::Ground => Self::Ground,
            Threat::Other => Self::Other,
            Threat::Near => Self::Near,
            Threat::Alert => Self::Alert,
        }
    }
}

/// Traffic as seen from the aircraft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrafficTrack {
    /// What was received.
    pub traffic: Traffic,
    /// How threatening it is.
    pub threat: Threat,
    /// Its distance, nautical miles.
    pub distance_nm: f64,
    /// Its true bearing, degrees.
    pub bearing_deg: f64,
    /// Its height above the aircraft, feet.
    pub above_ft: Option<f64>,
    /// How it moves seen from the aircraft, knots toward the north and the east.
    pub relative_kt: Option<[f64; 2]>,
}

impl TrafficTrack {
    fn as_core(&self) -> CoreTrack {
        CoreTrack {
            traffic: core_traffic(&self.traffic),
            threat: self.threat.into(),
            distance_nm: self.distance_nm,
            bearing_deg: self.bearing_deg,
            above_ft: self.above_ft,
            relative_kt: self.relative_kt,
        }
    }

    /// Where to look for it, as an hour of the clock, flying the true track `track_deg`.
    #[must_use]
    pub fn clock(&self, track_deg: f64) -> u8 {
        self.as_core().clock(track_deg)
    }

    /// Where it is, nautical miles north and east of the aircraft.
    #[must_use]
    pub fn place_nm(&self) -> [f64; 2] {
        self.as_core().place_nm()
    }

    /// Where it will be seen from the aircraft in `seconds`, as [`Self::place_nm`] has it.
    #[must_use]
    pub fn place_in_nm(&self, seconds: f64) -> Option<[f64; 2]> {
        self.as_core().place_in_nm(seconds)
    }

    /// The rate the distance shrinks at, knots; negative when it grows.
    #[must_use]
    pub fn closing_kt(&self) -> Option<f64> {
        self.as_core().closing_kt()
    }
}

impl Hazards {
    /// The traffic alert being given.
    #[must_use]
    pub fn traffic_alert(&self) -> Option<&TrafficTrack> {
        self.traffic
            .first()
            .filter(|track| track.threat == Threat::Alert)
    }

    /// There is a traffic alert that the crew has not seen yet.
    pub(in crate::suite) fn tells_of_traffic(&self) -> bool {
        self.traffic_alert().is_some() && !self.traffic_silenced
    }

    /// Not all the traffic around is received.
    pub(in crate::suite) fn lacks_traffic(&self) -> bool {
        self.service < TrafficService::Full
    }

    /// Judges the traffic, and calls what is new about it.
    pub(super) fn follow_traffic(
        &mut self,
        around: &Surroundings<'_>,
        (setup, lost_is_called): (TrafficSetup, bool),
        alerts: &mut Alerts,
    ) {
        let setup = setup.in_force();
        let was = core::mem::replace(&mut self.service, around.service);
        if self.service < was && lost_is_called {
            alerts.play(Sound::TrafficLost);
        }
        if self.service == TrafficService::Full && was != TrafficService::Full {
            alerts.play(Sound::Traffic);
        }
        let (Some(received), Some(fix)) = (around.traffic, around.fix) else {
            self.traffic.clear();
            return;
        };
        let mut tracks = judge(fix, around, received);
        if !setup.alerts || around.on_ground {
            for track in &mut tracks {
                track.threat = track.threat.min(Threat::Near);
            }
        }
        tracks.retain(|track| {
            matches!(track.threat, Threat::Alert | Threat::Ground)
                || setup.altitude.shows(track.above_ft)
        });
        tracks.sort_by(|a, b| {
            b.threat
                .cmp(&a.threat)
                .then(a.distance_nm.total_cmp(&b.distance_nm))
        });
        let known = |ident: &str| {
            self.traffic
                .iter()
                .any(|was| was.traffic.ident == ident && was.threat == Threat::Alert)
        };
        let is_new = tracks
            .iter()
            .any(|now| now.threat == Threat::Alert && !known(&now.traffic.ident));
        if is_new {
            alerts.play(Sound::Traffic);
        }
        self.traffic = tracks;
        self.traffic_silenced &= !is_new && self.traffic_alert().is_some();
    }
}

/// Judges the traffic `received` from the aircraft at `fix` via `avionics_traffic::judge_one`.
fn judge(fix: &GpsFix, around: &Surroundings<'_>, received: &[Traffic]) -> Vec<TrafficTrack> {
    let ownship = CoreOwnship {
        at: fix.at,
        pressure_altitude_ft: around.pressure_altitude_ft,
        gps_altitude_ft: fix.altitude_ft,
        vs_fpm: around.vs_fpm,
        gps_vertical_fpm: fix.vertical_fpm,
        track_deg: fix.track_deg,
        ground_speed_kt: fix.ground_speed_kt,
        on_ground: around.on_ground,
    };
    received
        .iter()
        .filter_map(|traffic| {
            let judged = judge_one(&ownship, &core_traffic(traffic))?;
            Some(TrafficTrack {
                traffic: traffic.clone(),
                threat: judged.threat.into(),
                distance_nm: judged.distance_nm,
                bearing_deg: judged.bearing_deg,
                above_ft: judged.above_ft,
                relative_kt: judged.relative_kt,
            })
        })
        .collect()
}

fn core_traffic(traffic: &Traffic) -> CoreTraffic {
    CoreTraffic {
        ident: Ident::default(),
        at: traffic.at,
        altitude_ft: traffic.altitude_ft,
        geometric_ft: traffic.geometric_ft,
        vs_fpm: traffic.vs_fpm,
        track_deg: traffic.track_deg,
        ground_speed_kt: traffic.ground_speed_kt,
        on_ground: traffic.on_ground,
        vehicle: traffic.vehicle,
        age_s: traffic.age_s,
    }
}
