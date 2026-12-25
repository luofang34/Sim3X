//! Messages about the flight: the next turn, the arrival, the descent and the tanks.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use libm::tan;
use serde::{Deserialize, Serialize};

use crate::earth::wrap_180;
use crate::legs::turn_bank_deg;
use crate::sensed::GpsFix;

use super::alerts::Alerts;
use super::fms::Fms;
use super::messages::{Cause, Notice};
use super::selections::compass;
use super::settings::{AlarmSetup, NextWaypointAlarm};
use super::vnav::{Vnav, VnavEvent};

#[cfg(test)]
mod tests;

/// Bank a turn may need before it is called steep, degrees.
const STEEP_BANK_DEG: f64 = 25.0;
/// A steep turn is told this long before the waypoint, seconds. The guide gives no time; that
/// of an older navigator of the same family has about a minute (190-00140-60 Rev. H, the list
/// of its messages).
const STEEP_AHEAD_S: f64 = 60.0;
/// The descent has begun once the aircraft is no further below the path than this, feet.
const BEGUN_FT: f64 = 10.0;

/// What has been told of the turn ahead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Turn {
    /// The waypoint it is at.
    ident: String,
    /// The track that follows, once the alarm for the next waypoint was due.
    track: Option<String>,
    steep: bool,
}

/// What has been told already, and what of it still holds.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Advisories {
    turn: Option<Turn>,
    /// The destination that is near.
    arrival: Option<String>,
    /// The descent is about to begin.
    descent: bool,
    /// Its end is near.
    target: bool,
}

/// What the advisories are judged from.
pub(super) struct Progress<'a> {
    pub(super) fix: Option<&'a GpsFix>,
    pub(super) fms: &'a Fms,
    pub(super) variation_deg: f64,
    /// The tanks are to be changed now.
    pub(super) tanks_due: bool,
    pub(super) flying: bool,
    pub(super) uptime_s: f64,
}

impl Advisories {
    pub(super) fn step(
        &mut self,
        progress: &Progress<'_>,
        alarms: &AlarmSetup,
        alerts: &mut Alerts,
    ) {
        if progress.tanks_due {
            alerts.tell(Notice::SwitchTanks.text(), progress.uptime_s);
        }
        let flown = progress.fix.filter(|_| progress.flying);
        self.turn = flown.and_then(|fix| self.next_turn(progress, fix, alarms));
        self.arrival = flown.and_then(|_| arrival(progress, alarms));
    }

    /// Follows the vertical profile and what just happened on it.
    pub(super) fn follow_descent(&mut self, vnav: &Vnav, event: Option<VnavEvent>) {
        match event {
            Some(VnavEvent::Approaching) => self.descent = true,
            Some(VnavEvent::NearTarget) => self.target = true,
            None => {}
        }
        let above_ft = vnav.path.and_then(|path| path.above_ft);
        self.descent &= above_ft.is_some_and(|above| above < -BEGUN_FT) && !self.target;
        self.target &= above_ft.is_some();
    }

    /// What holds a message now.
    pub(super) fn causes(&self) -> Vec<Cause> {
        let mut causes = Vec::new();
        if let Some(turn) = &self.turn {
            causes.extend(turn.track.clone().map(Cause::new));
            causes.extend(turn.steep.then_some(Notice::SteepTurn.into()));
        }
        if let Some(ident) = &self.arrival {
            causes.push(Cause::new(format!("Arriving at {ident}")));
        }
        if self.descent {
            causes.push(Notice::ApproachingProfile.into());
        }
        if self.target {
            causes.push(Notice::ApproachingTarget.into());
        }
        causes
    }

    /// What is to be told of the turn at the next waypoint. The track that follows is told as
    /// the pilot has set the alarm, a steep turn whether there is an alarm or not. Told once,
    /// either holds until the turn is over, however the speed changes.
    fn next_turn(
        &self,
        progress: &Progress<'_>,
        fix: &GpsFix,
        alarms: &AlarmSetup,
    ) -> Option<Turn> {
        let guidance = progress.fms.guidance?;
        let now = progress.fms.leg.as_ref()?.to.ends_at()?;
        let next = progress.fms.next_leg()?.figures(Some(now.at), true);
        let told = self.turn.as_ref().filter(|told| told.ident == now.ident);
        let within = |seconds: f64| guidance.ete_s.is_some_and(|ete| ete <= seconds);
        let (alarm, due) = match alarms.next_waypoint {
            NextWaypointAlarm::Off => (false, false),
            NextWaypointAlarm::Distance(nm) => {
                (true, guidance.ahead_nm.is_some_and(|ahead| ahead <= nm))
            }
            NextWaypointAlarm::Time(seconds) => (true, within(f64::from(seconds))),
        };
        let track = told.and_then(|told| told.track.clone()).or_else(|| {
            let magnetic = compass(next.course_deg? - progress.variation_deg);
            due.then(|| format!("Next DTK {magnetic:03.0}°"))
        });
        let steep = || {
            let turn = wrap_180(next.course_deg? - guidance.course_deg);
            Some(bank_deg(turn, next.nm?, fix.ground_speed_kt) > STEEP_BANK_DEG)
        };
        let steep = told.is_some_and(|told| told.steep)
            || within(STEEP_AHEAD_S) && steep().unwrap_or_default();
        Some(Turn {
            ident: now.ident.clone(),
            track: track.filter(|_| alarm),
            steep,
        })
    }
}

/// The bank that turns by `turn_deg` in no more room than a leg of `nm` leaves, degrees.
fn bank_deg(turn_deg: f64, nm: f64, speed_kt: f64) -> f64 {
    let half = (turn_deg.abs().min(150.0) / 2.0).to_radians();
    let radius_nm = (nm / tan(half).max(0.05)).max(0.05);
    turn_bank_deg(speed_kt, radius_nm)
}

/// The destination, while the aircraft in the air is near it.
fn arrival(progress: &Progress<'_>, alarms: &AlarmSetup) -> Option<String> {
    let within = alarms.arrival_nm?;
    let guidance = progress.fms.guidance?;
    // The active leg is the one the flight ends with, or leads to a point by itself.
    if progress.fms.landing().is_some_and(|last| last > 0) {
        return None;
    }
    let last = progress.fms.leg.as_ref()?.to.ends_at()?;
    (guidance.ahead_nm? <= within).then(|| last.ident.clone())
}
