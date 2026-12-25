//! The avionics: everything the displays show, and everything their pilots have set.
//!
//! One suite runs beside the sensors. A display draws from a copy of it and sends back
//! commands, so any number of displays agree.

pub mod advisories;
pub mod afcs;
pub mod alerts;
pub mod baro_sync;
pub mod checks;
mod commands;
pub mod emergency_glide;
pub mod engine;
mod fitted;
pub mod flight;
pub mod fms;
pub mod glide;
pub mod hazards;
pub mod load;
pub mod log_row;
pub mod logs;
pub mod memory;
pub mod messages;
pub mod nav;
pub mod proximity;
pub mod radios;
pub mod receiver;
pub mod safe;
pub mod selections;
pub mod settings;
mod standing;
mod status;
pub mod tanks;
pub mod timers;
pub mod updates;
pub mod vnav;

#[cfg(test)]
mod tests;

use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::aircraft::Aircraft;
use crate::navdata::{NavDb, NavPoint, PointKind};
use crate::sensed::{Navigator, Sensed};

use advisories::{Advisories, Progress};
use afcs::{Afcs, Situation};
use alerts::{Alerts, Sound};
use baro_sync::BaroSync;
use checks::Checks;
use emergency_glide::EmergencyGlide;
use engine::EngineMonitor;
use flight::FlightData;
use fms::{Aboard, Fms, LegLine};
use glide::{Glide, Start};
use hazards::{Hazards, Surroundings};
use load::Load;
use logs::Logs;
use messages::Installed;
use nav::{Airports, Around, Nav, SourceKind};
use proximity::Proximity;
use radios::Radios;
use receiver::Receiver;
use safe::SafeAltitudes;
use selections::Selections;
use settings::Settings;
pub use status::{AhrsInput, DisplayPower, Reversion, Status};
use tanks::TankTimer;
use timers::{Motion, Timers};
use updates::Updates;
use vnav::{Vnav, VnavEvent};

/// Seconds between two looks at the database for the airports around.
const AROUND_EVERY_S: f64 = 5.0;

/// Longest step the laws and the timers are run over, seconds. More time than this between
/// two steps is an interruption, not a flight.
const LONGEST_STEP_S: f64 = 1.0;

/// The avionics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suite {
    /// The aircraft it is configured for.
    pub aircraft: Aircraft,
    /// What the sensors gave last, with the standby's data where it stands in.
    pub sensed: Sensed,
    /// Quantities worked out from it.
    pub flight: FlightData,
    /// The pilot's selections.
    pub selections: Selections,
    /// The radios.
    pub radios: Radios,
    /// The navigation source.
    pub nav: Nav,
    /// The flight plan and its guidance.
    pub fms: Fms,
    /// Vertical navigation.
    pub vnav: Vnav,
    /// The flight director and autopilot.
    pub afcs: Afcs,
    /// The engine monitor.
    pub engine: EngineMonitor,
    /// Alerts, messages and sounds.
    pub alerts: Alerts,
    /// Terrain, obstacles and traffic.
    pub hazards: Hazards,
    /// The timers.
    pub timers: Timers,
    /// The reminder to change tanks.
    pub tanks: TankTimer,
    /// The logs of flights and tracks.
    pub logs: Logs,
    /// The waypoints the pilot is warned of coming near.
    pub proximity: Proximity,
    /// The display's own satellite receiver.
    pub receiver: Receiver,
    /// What the pilot has set up.
    pub settings: Settings,
    /// The load.
    pub load: Load,
    /// The checklists of the memory card, and what of them is ticked.
    pub checks: Checks,
    /// The nearest airport.
    pub nearest_airport: Option<NavPoint>,
    /// The glide.
    pub glide: Glide,
    /// What helps the crew to fly it when the engine has stopped.
    pub emergency_glide: EmergencyGlide,
    /// Altitudes that clear the ground.
    pub safe: SafeAltitudes,
    /// The health of the sensors.
    pub status: Status,
    /// What keeps the two altimeters on one setting.
    pub baro_sync: BaroSync,
    /// The databases on the memory card.
    pub updates: Updates,
    advisories: Advisories,
    installed: Installed,
    since_around_s: f64,
    /// For how long there has been more carbon monoxide than each amount the crew is
    /// cautioned of, seconds.
    co_above_s: [f64; 4],
}

impl Suite {
    /// The avionics of `aircraft` as power is applied.
    #[must_use]
    pub fn new(aircraft: Aircraft) -> Self {
        Self {
            sensed: Sensed::default(),
            flight: FlightData::default(),
            selections: Selections::default(),
            radios: Radios::new(&aircraft.registration),
            nav: Nav::default(),
            fms: Fms::fitted(aircraft.navigators),
            vnav: Vnav::default(),
            afcs: Afcs::default(),
            engine: EngineMonitor::default(),
            alerts: Alerts::default(),
            hazards: Hazards::default(),
            timers: Timers::default(),
            tanks: TankTimer::default(),
            logs: Logs::default(),
            proximity: Proximity::default(),
            receiver: Receiver::default(),
            settings: Settings::default(),
            load: Load::new(&aircraft.mass),
            checks: Checks::default(),
            nearest_airport: None,
            glide: Glide::default(),
            emergency_glide: EmergencyGlide::default(),
            safe: SafeAltitudes::default(),
            status: Status::default(),
            baro_sync: BaroSync::default(),
            updates: Updates::default(),
            advisories: Advisories::default(),
            installed: Installed::default(),
            since_around_s: AROUND_EVERY_S,
            co_above_s: [0.0; 4],
            aircraft,
        }
    }

    /// Takes new sensor data `dt_s` after the last and works everything out again.
    pub fn step(&mut self, sensed: Sensed, dt_s: f64, db: &dyn NavDb) {
        let dt_s = if dt_s.is_finite() {
            dt_s.clamp(0.0, LONGEST_STEP_S)
        } else {
            0.0
        };
        self.sensed = sensed;
        self.sensed.discard_invalid();
        let probes = self.aircraft.engine.probes;
        probes.keep_fitted(&mut self.sensed.engine);
        if !self.aircraft.navigators.external {
            // The transponder then has a receiver of its own, which finds what this one does.
            self.sensed.navigator = Navigator {
                fix: self.sensed.gps,
                ..Navigator::default()
            };
        }
        self.power_display(dt_s, db);
        self.receiver.step(&self.sensed);
        self.fms.navigator.lend_position(&mut self.sensed);
        self.status.stand_in(&mut self.sensed, dt_s);
        self.look_around(dt_s, db);
        self.share_baro(dt_s);
        self.flight
            .step(&self.sensed, self.selections.baro_inhg, dt_s);
        self.radios.step(&mut self.sensed, dt_s);
        self.nav.range(&self.sensed, db);
        self.navigate_with(Some(db));
        self.nav.measure(&self.sensed, db);
        self.go_on_gliding(dt_s, db);
        self.fly(dt_s);
        let reset = self.settings.engine.fuel_used_reset;
        self.engine
            .begin_flight(&self.sensed, self.timers.flying, reset);
        let burnt_gal = self.engine.step(
            (&self.sensed.engine, self.sensed.ages.engine_s),
            &self.aircraft,
            self.timers.flying,
            dt_s,
        );
        self.keep_time(dt_s);
        self.measure_cabin(dt_s);
        self.watch(dt_s, burnt_gal, db);
    }

    /// Keeps the altimeter and that of the standby on one setting.
    fn share_baro(&mut self, dt_s: f64) {
        let standby = self.sensed.standby.and_then(|standby| standby.baro_inhg);
        let ours = self.selections.baro_inhg;
        let taken = self
            .baro_sync
            .step(self.settings.pfd.baro_sync, ours, standby, dt_s);
        if let Some(inhg) = taken {
            self.selections.set_baro(inhg);
        }
    }

    /// What the database has about the place the aircraft is at.
    fn look_around(&mut self, dt_s: f64, db: &dyn NavDb) {
        self.since_around_s += dt_s;
        let due = self.since_around_s >= AROUND_EVERY_S;
        if due {
            self.since_around_s = 0.0;
            self.installed = Installed::look(&self.fms, db);
        }
        let Some(fix) = self.sensed.gps else {
            self.flight.above_ground_ft = None;
            self.safe = SafeAltitudes::default();
            return;
        };
        self.flight.above_ground_ft = db
            .terrain_ft(fix.at)
            .map(|ground| (fix.altitude_ft - ground).max(0.0));
        if !due {
            return;
        }
        self.flight.variation_deg = db.variation_deg(fix.at);
        self.nearest_airport = db.nearest(PointKind::Airport, fix.at, 1).into_iter().next();
        let start = Start {
            at: fix.at,
            altitude_ft: fix.altitude_ft,
            track_deg: fix.track_deg,
            wind: self.flight.wind,
        };
        self.look_at_glide(start, db);
        let leg_end = self.fms.leg.as_ref().and_then(|leg| leg.to.place());
        self.safe = SafeAltitudes::from(fix.at, leg_end, db);
    }

    fn navigate(&mut self) {
        self.navigate_with(None);
    }

    fn navigate_with(&mut self, db: Option<&dyn NavDb>) {
        let fix = self.sensed.gps;
        let variation = self.flight.variation_deg;
        let steered = self.fms.source;
        let attitude = self.sensed.attitude;
        let aboard = Aboard::of(&self.flight, &self.aircraft.autopilot, attitude);
        self.fms.step(&self.sensed, aboard);
        if self.fms.source != steered {
            self.check_descent();
        }
        let speed = fix.map(|fix| fix.ground_speed_kt);
        let event = self.vnav.step(&self.fms, speed, self.flight.altitude_ft);
        let event = event.filter(|_| self.vnav.messages);
        self.advisories.follow_descent(&self.vnav, event);
        if event == Some(VnavEvent::Approaching) {
            self.alerts.play(Sound::VerticalTrack);
        }
        let tuned = [0, 1].map(|n| self.receiver_kind(n).unwrap_or(SourceKind::Vor));
        let airports = Airports {
            nearest: self.nearest_airport.as_ref(),
            best: self.glide.pointed.as_ref(),
        };
        // Only a fresh receiver sample may cause an automatic source change.
        if let Some(db) = db {
            self.nav.switch_to_localizer(&self.sensed, &self.fms, db);
        }
        self.nav.step(
            &self.sensed,
            &self.fms,
            &mut self.selections,
            variation,
            Around { airports, tuned },
        );
    }

    /// The lines of the flight plan as they are drawn, for an aircraft that flies as this
    /// one does now.
    #[must_use]
    pub fn plan_lines(&self) -> Vec<LegLine> {
        let attitude = self.sensed.attitude;
        let aboard = Aboard::of(&self.flight, &self.aircraft.autopilot, attitude);
        self.fms.lines(self.flight.last_fix.as_ref(), aboard)
    }

    /// What the flight director reads.
    fn situation(&self) -> Situation<'_> {
        Situation {
            sensed: &self.sensed,
            altitude_ft: self.flight.altitude_ft,
            tas_kt: self.flight.tas_kt,
            track_deg: self.flight.track_deg,
            accel_kt_s: self.flight.accel_kt_s,
            above_ground_ft: self.flight.above_ground_ft,
            variation_deg: self.flight.variation_deg,
            // While nothing is selected there is no altitude to level off at.
            selected_ft: self.selections.altitude_ft.unwrap_or(f64::INFINITY),
            nav: &self.nav,
            fms: &self.fms,
            vnav: &self.vnav,
            has_navdata: self.installed.has_navigation(),
            limits: &self.aircraft.autopilot,
            speed_unit: self.aircraft.speed_unit,
        }
    }

    fn fly(&mut self, dt_s: f64) {
        if !self.aircraft.has_own_autopilot() {
            return;
        }
        let mut afcs = self.afcs.clone();
        let mut selections = self.selections;
        afcs.step(&self.situation(), &mut selections, dt_s);
        self.selections = selections;
        if afcs.engaged && !self.afcs.engaged {
            self.alerts.play(Sound::EngagingAutopilot);
        }
        self.go_on_with(afcs);
    }

    /// Takes the director as it now is, and tells aloud what has let go of the controls. One
    /// that flies nothing stays as it is.
    fn go_on_with(&mut self, afcs: Afcs) {
        if !self.aircraft.has_own_autopilot() {
            return;
        }
        if afcs.disconnect.is_some() && self.afcs.disconnect.is_none() {
            self.alerts.play(Sound::Disconnect);
        }
        if afcs.yaw_disconnect.is_some() && self.afcs.yaw_disconnect.is_none() {
            self.alerts.play(Sound::YawDamper);
        }
        if afcs.limit.is_some() && afcs.limit != self.afcs.limit {
            self.alerts.play(Sound::Airspeed);
        }
        self.afcs = afcs;
    }

    fn keep_time(&mut self, dt_s: f64) {
        let speed = self
            .sensed
            .gps
            .map(|fix| fix.ground_speed_kt)
            .or(self.sensed.air.map(|air| air.ias_kt));
        let speed_kt = speed.unwrap_or(0.0);
        let motion = Motion {
            speed_kt,
            on_ground: self.sensed.on_ground,
        };
        self.timers.step(motion, dt_s);
        // Without a tachometer the flight itself tells that the engine runs.
        let rpm = self.sensed.engine.rpm;
        let progress = logs::Progress {
            at: self.sensed.gps.map(|fix| fix.at),
            speed_kt,
            track_deg: self.sensed.gps.map_or(0.0, |fix| fix.track_deg),
            utc_s: self.sensed.utc_s,
            airport: self.nearest_airport.as_ref().map(|a| a.ident.as_str()),
            engine_runs: rpm.map_or(self.timers.flying, |rpm| rpm > engine::RUNNING_RPM),
            flying: self.timers.flying,
        };
        self.logs.step(&progress, &self.settings.track, dt_s);
        self.proximity.follow(&self.fms.user_points);
    }

    fn watch(&mut self, dt_s: f64, burnt_gal: f64, db: &dyn NavDb) {
        let sounds = self.settings.sound;
        let altitude = self.flight.altitude_ft;
        let vs_fpm = self.sensed.air.map_or(0.0, |air| air.vs_fpm);
        self.alerts
            .watch_altitude(altitude, self.selections.altitude_ft, sounds.altitude, dt_s);
        self.alerts.watch_minimums(
            altitude,
            self.selections.minimums_ft,
            vs_fpm < 0.0,
            sounds.minimums,
        );
        let around = Surroundings {
            fix: self.sensed.gps.as_ref(),
            altitude_ft: altitude,
            pressure_altitude_ft: self.sensed.air.map(|air| air.pressure_alt_ft),
            vs_fpm,
            above_ground_ft: self.flight.above_ground_ft,
            on_ground: self.sensed.on_ground,
            traffic: self.sensed.traffic.as_deref(),
            service: self.sensed.traffic_service(),
            user_points: &self.fms.user_points,
            // Of a glide that leads to no airport the heights above the ground are called.
            destination: hazards::destination(&self.fms)
                .filter(|_| !self.emergency_glide.leads_nowhere()),
            terrain_failed: self.sensed.terrain_failed,
        };
        self.hazards
            .step(&around, &self.settings, db, &mut self.alerts, dt_s);
        let progress = Progress {
            fix: self.sensed.gps.as_ref(),
            fms: &self.fms,
            variation_deg: self.flight.variation_deg,
            tanks_due: self.tanks.step(
                self.timers.flying,
                (dt_s, burnt_gal),
                &self.settings.alarms,
            ),
            flying: self.timers.flying,
            uptime_s: self.sensed.uptime_s,
        };
        self.advisories
            .step(&progress, &self.settings.alarms, &mut self.alerts);
        let mut causes = self.status.causes(
            &self.sensed,
            &self.aircraft.engine,
            self.afcs.protection.enabled || !self.aircraft.has_own_autopilot(),
        );
        causes.extend(self.causes_of_units());
        self.alerts.hold(&causes);
        let messages = self.message_causes();
        self.alerts
            .hold_messages(&messages, self.sensed.uptime_s, dt_s);
    }
}
