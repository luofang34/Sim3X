//! Terrain, obstacle, airspace and traffic alerting.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

mod airspace;
mod runways;
mod sink;
mod terrain;
#[cfg(test)]
mod tests;
mod threat;
mod traffic;

pub use airspace::{MARGIN_FT, Nearness, Standing, reach_nm, standing};
pub use traffic::{Threat, TrafficTrack};

use serde::{Deserialize, Serialize};

use avionics_base::readings::Feet;
use avionics_systems::landing::Landing;

use crate::earth::LatLon;
use crate::navdata::{NavDb, NavPoint};
use crate::sensed::{GpsFix, Traffic, TrafficService};

use super::alerts::{AlertLevel, Alerts, Sound};
use super::fms::{Fms, LegKind};
use super::messages::Cause;
use super::settings::{AlarmSetup, Settings, TerrainSetup};

/// Seconds between two looks at the terrain ahead.
const TERRAIN_EVERY_S: f64 = 1.0;
/// How long an alert is kept once the looks end at the runway the aircraft comes down to,
/// seconds. In gusts it seems to come down to it at one moment and to pass over it at the next,
/// and an alert of what lies behind the runway would come and go with them. So long it holds over
/// swings of up to half a minute.
const KEPT_S: f64 = 15.0;
/// Seconds between two looks at the airspaces ahead.
const AIRSPACE_EVERY_S: f64 = 5.0;
/// Seconds before the voice of a caution repeats itself. A warning is said again and again
/// without a pause. Both are those of the ground ahead in TSO-C151b, appendix 1, table 4-2,
/// which is written for larger equipment; the table for equipment as this names no periods, so
/// that they are taken over is our own choice.
const REPEAT_S: f64 = 7.0;
/// Height the descent is called at, feet.
const CALL_FT: f64 = 500.0;
/// The aircraft must have been this high since the last call, feet.
const CALL_ARM_FT: f64 = 675.0;
/// It is not coming down to land farther from the place than this, nautical miles.
const CALL_NM: f64 = 5.0;

/// What a terrain alert is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HazardKind {
    /// The ground ahead.
    Terrain,
    /// An obstacle ahead.
    Obstacle,
    /// The ground coming up too fast.
    DescentRate,
}

/// A terrain alert.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HazardAlert {
    /// What it is about.
    pub kind: HazardKind,
    /// How urgent it is.
    pub level: AlertLevel,
    /// The more pressing of its level: a caution of ground the aircraft would meet, not
    /// only pass over too low, and a warning with little time left.
    pub pressing: bool,
    /// Where the aircraft would hit, when it is known.
    pub at: Option<LatLon>,
}

impl HazardAlert {
    /// The word on the plate of the flight display. Ground that comes up too fast is
    /// terrain: only the voice tells it apart.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self.kind {
            HazardKind::Terrain | HazardKind::DescentRate => "TERRAIN",
            HazardKind::Obstacle => "OBSTACLE",
        }
    }

    const fn sound(&self) -> Sound {
        let warning = matches!(self.level, AlertLevel::Warning);
        match (self.kind, warning, self.pressing) {
            (HazardKind::Terrain, false, false) => Sound::CautionTerrain,
            (HazardKind::Terrain, false, true) => Sound::CautionTerrainAhead,
            (HazardKind::Terrain, true, false) => Sound::TerrainPullUp,
            (HazardKind::Terrain, true, true) => Sound::TerrainTwicePullUp,
            (HazardKind::Obstacle, false, false) => Sound::CautionObstacle,
            (HazardKind::Obstacle, false, true) => Sound::CautionObstacleAhead,
            (HazardKind::Obstacle, true, false) => Sound::ObstaclePullUp,
            (HazardKind::Obstacle, true, true) => Sound::ObstacleTwicePullUp,
            (HazardKind::DescentRate, false, _) => Sound::CautionSinkRate,
            (HazardKind::DescentRate, true, false) => Sound::SinkRatePullUp,
            (HazardKind::DescentRate, true, true) => Sound::PullUp,
        }
    }

    /// What of two alerts is given first, by the order of TSO-C151b, appendix 1, table 4-3. It
    /// parts the two alerts of a sink: its warning is above any of the ground ahead, its caution
    /// beneath them all. The table has no order within a line; there the more pressing is first.
    const fn urgency(&self) -> (u8, bool) {
        let warning = matches!(self.level, AlertLevel::Warning);
        let line = match (self.kind, warning) {
            (HazardKind::DescentRate, true) => 3,
            (HazardKind::Terrain | HazardKind::Obstacle, true) => 2,
            (HazardKind::Terrain | HazardKind::Obstacle, false) => 1,
            (HazardKind::DescentRate, false) => 0,
        };
        (line, self.pressing)
    }

    /// How near the harm is, whatever does it.
    const fn gravity(&self) -> (AlertLevel, bool) {
        (self.level, self.pressing)
    }
}

/// The hazards around the aircraft.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Hazards {
    /// The terrain alert being given.
    pub terrain: Option<HazardAlert>,
    /// The pilot has seen the terrain alert: its voice and its window are put away until
    /// there is a more urgent one.
    pub terrain_silenced: bool,
    /// The way looked along for alerts leads over ground whose height is not known: nothing
    /// is said of that ground.
    pub uncharted_ahead: bool,
    /// The traffic being received, the most threatening first, without what the altitude
    /// mode leaves out.
    pub traffic: Vec<TrafficTrack>,
    /// The pilot has seen the traffic alerts: their window is put away until there is
    /// another.
    pub traffic_silenced: bool,
    service: TrafficService,
    since_terrain_s: f64,
    since_airspace_s: f64,
    since_voice_s: f64,
    /// The alerts of the last [`REPEAT_S`], one of each urgency, with how long ago it was last
    /// found, seconds. Looks without an alert between them do not make it news: at the edge of
    /// its line one comes and goes with every gust.
    told: Vec<(HazardAlert, f64)>,
    /// The alert of the last look that did not end at a runway, and how long ago that was,
    /// seconds.
    kept: Option<(HazardAlert, f64)>,
    call_armed: bool,
    airspaces_told: Vec<(String, airspace::Nearness)>,
}

/// What the hazards are judged from.
pub(super) struct Surroundings<'a> {
    pub(super) fix: Option<&'a GpsFix>,
    pub(super) altitude_ft: Option<f64>,
    pub(super) pressure_altitude_ft: Option<f64>,
    pub(super) vs_fpm: f64,
    pub(super) above_ground_ft: Option<f64>,
    pub(super) on_ground: bool,
    pub(super) traffic: Option<&'a [Traffic]>,
    pub(super) service: TrafficService,
    /// The waypoints the pilot stored, some of them airports.
    pub(super) user_points: &'a [NavPoint],
    /// Where it comes down to land.
    pub(super) landing: Option<Landing>,
    /// The terrain and obstacles aboard cannot be read right: nothing may be judged from them.
    pub(super) terrain_failed: bool,
}

/// Where the aircraft comes down to land: the runway of the approach in the plan, else the
/// airport it is flying to. That is the one it flies direct to, away from the plan and from its
/// approach, else the last of the plan.
pub(super) fn landing(fms: &Fms, db: &dyn NavDb) -> Option<Landing> {
    let direct = fms.leg.as_ref().filter(|leg| leg.kind == LegKind::DirectTo);
    let approach = fms.approach().filter(|_| direct.is_none());
    let runway = approach.and_then(|loaded| loaded.runway_end(db));
    let direct = direct.and_then(|leg| leg.to.point());
    let mut airports = direct.into_iter().chain(fms.plan.points().rev());
    let airport = airports.find(|point| point.is_airport());
    let airport = airport.or_else(|| fms.plan.destination());
    let destination = airport.map(|airport| Landing {
        at: airport.at,
        elevation: airport.elevation_ft.map(Feet),
    });
    Landing::called_above(runway, destination)
}

impl Hazards {
    pub(super) fn step(
        &mut self,
        around: &Surroundings<'_>,
        settings: &Settings,
        db: &dyn NavDb,
        alerts: &mut Alerts,
        dt_s: f64,
    ) {
        let setup = settings.hazards;
        let watched = setup.terrain.alerts && !around.terrain_failed;
        self.since_terrain_s += dt_s;
        self.since_airspace_s += dt_s;
        self.follow_traffic(around, (setup.traffic, settings.sound.traffic_lost), alerts);
        // Before the caution of a sink, as in the order of the alerts.
        if watched {
            self.call_five_hundred(around, db, alerts);
        }
        if self.since_terrain_s >= TERRAIN_EVERY_S {
            let since_s = core::mem::take(&mut self.since_terrain_s);
            let found = watched.then(|| terrain::look(around, &setup.terrain, db));
            let found = found.unwrap_or_default();
            self.uncharted_ahead = found.uncharted;
            let alert = self.steadied(&found, &setup.terrain, since_s);
            self.give(alert, since_s, alerts);
        }
        if self.since_airspace_s >= AIRSPACE_EVERY_S {
            self.since_airspace_s = 0.0;
            self.watch_airspaces(around, &settings.alarms, db);
        }
    }

    /// What the airspaces around hold a message with.
    pub(super) fn airspace_causes(&self) -> impl Iterator<Item = Cause> + '_ {
        self.airspaces_told.iter().map(|(name, nearness)| {
            Cause::about(name, told_of(name, *nearness), nearness.urgency())
        })
    }

    /// The alert of a look, or the one kept from before if that is more urgent and graver: one
    /// whose cause is gone does not hide another as grave whose cause is there. The first look
    /// beyond the runway is given at once: only its end waits.
    fn steadied(
        &mut self,
        look: &terrain::Look,
        setup: &TerrainSetup,
        since_s: f64,
    ) -> Option<HazardAlert> {
        if !look.to_runway {
            let ahead = |alert: &HazardAlert| alert.kind != HazardKind::DescentRate;
            self.kept = look.alert.filter(ahead).map(|alert| (alert, 0.0));
            return look.alert;
        }
        self.kept = self
            .kept
            .map(|(alert, age_s)| (alert, age_s + since_s))
            .filter(|(alert, age_s)| *age_s < KEPT_S && terrain::wanted(setup, alert));
        let outdoes = |kept: &HazardAlert| {
            look.alert.is_none_or(|found| {
                kept.urgency() > found.urgency() && kept.gravity() > found.gravity()
            })
        };
        let kept = self.kept.map(|(alert, _)| alert);
        kept.filter(outdoes).or(look.alert)
    }

    fn give(&mut self, found: Option<HazardAlert>, since_s: f64, alerts: &mut Alerts) {
        self.terrain = found;
        // By looks: the short steps between them add up to a little less than the seconds they
        // make, and the voice would wait for one look more.
        self.since_voice_s += since_s;
        for (_, age_s) in &mut self.told {
            *age_s += since_s;
        }
        self.told.retain(|(_, age_s)| *age_s < REPEAT_S);
        // A graver one is news also where the order of the alerts has it behind the last: that
        // the crew has silenced the warning of a sink is not to hide the ground it led to. It is
        // held against all that was told of late, not the last alone: of two that gusts bring by
        // turns each could be news after the other, at every look.
        let is_news = found.is_some_and(|found| {
            let mut told = self.told.iter().map(|(told, _)| told);
            let graver = told.clone().all(|told| found.gravity() > told.gravity());
            graver || told.all(|told| found.urgency() > told.urgency())
        });
        if let Some(found) = found {
            self.told
                .retain(|(told, _)| told.urgency() != found.urgency());
            self.told.push((found, 0.0));
        }
        self.terrain_silenced &= found.is_some() && !is_news;
        let is_due = self.pull_up().is_none() && self.since_voice_s >= REPEAT_S;
        if let Some(alert) = found
            && (is_news || is_due)
            && !self.terrain_silenced
        {
            self.since_voice_s = 0.0;
            alerts.play(alert.sound());
        }
        if self.pull_up().is_some() {
            // It goes on being said: a caution after it waits from its last word.
            self.since_voice_s = 0.0;
        }
    }

    /// The voice of the warning that stands and that the crew has not silenced. It is to be said
    /// again and again for as long as this gives it.
    #[must_use]
    pub fn pull_up(&self) -> Option<Sound> {
        let warning = |alert: &HazardAlert| alert.level == AlertLevel::Warning;
        let standing = self.terrain.filter(warning);
        let standing = standing.filter(|_| !self.terrain_silenced);
        standing.map(|alert| alert.sound())
    }

    /// The crew has seen the terrain alert.
    pub(super) fn silence_terrain(&mut self) {
        self.terrain_silenced = self.terrain.is_some();
        if let Some(seen) = self.terrain {
            // It is the caution that the crew has silenced, not the warning from before it.
            self.told.retain(|(told, _)| told.level <= seen.level);
        }
    }

    /// The call at five hundred feet above the place the aircraft comes down to.
    fn call_five_hundred(
        &mut self,
        around: &Surroundings<'_>,
        db: &dyn NavDb,
        alerts: &mut Alerts,
    ) {
        let near = |landing: &Landing| {
            around
                .fix
                .is_some_and(|fix| fix.at.distance_nm(landing.at) <= CALL_NM)
        };
        let elevation = |landing: Landing| {
            let charted = landing.elevation.map(|Feet(feet)| feet);
            charted.or_else(|| db.terrain_ft(landing.at))
        };
        let above = around
            .landing
            .filter(near)
            .and_then(elevation)
            .zip(around.altitude_ft)
            .map(|(elevation, altitude)| altitude - elevation);
        let Some(above) = above else { return };
        if above > CALL_ARM_FT {
            self.call_armed = true;
        } else if above <= CALL_FT && self.call_armed {
            self.call_armed = false;
            if around.vs_fpm < 0.0 {
                alerts.play(Sound::FiveHundred);
            }
        }
    }

    /// The pilot was told of an airspace the aircraft is still near, and has not yet looked
    /// at the message.
    #[must_use]
    pub fn airspace_alert(&self, alerts: &Alerts) -> bool {
        let mut unseen = alerts.messages.iter().filter(|message| !message.seen);
        unseen.any(|message| {
            let mut told = self.airspaces_told.iter();
            told.any(|(name, nearness)| message.text == told_of(name, *nearness))
        })
    }

    fn watch_airspaces(&mut self, around: &Surroundings<'_>, alarms: &AlarmSetup, db: &dyn NavDb) {
        let flown = around.fix.zip(around.altitude_ft);
        self.airspaces_told = flown
            .filter(|_| !around.on_ground)
            .map(|(fix, altitude)| airspace::near(fix, altitude, alarms.airspace, db))
            .unwrap_or_default();
    }
}

fn told_of(name: &str, nearness: Nearness) -> String {
    format!("{}: {name}", nearness.text())
}
