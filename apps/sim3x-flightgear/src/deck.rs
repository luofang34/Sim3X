//! The avionics in an aircraft whose sensors are FlightGear's records.
//!
//! Two clocks run here. As long as records come, the avionics live by the clock of the
//! simulation, which the records carry: it stands still in a pause and hurries when the
//! user has it hurry. When none comes any more they live by the clock on the wall, and
//! their readings grow old by it until every instrument is flagged.

mod course;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::failures::{Failures, PlannedFailure};
use sim3x_avionics::sensed::{Ages, Sensed, Yoke};
use sim3x_avionics::suite::engine::EngineCommand;
use sim3x_avionics::suite::memory::Memory;
use sim3x_flightgear::{Controls, Record, Sensing, Servos, yoke};
use sim3x_panel::CrewAction;
use tracing::{debug, info, warn};

use course::{Course, Moment};

const REGISTRATION: &str = "N642SP";
/// FlightGear may take this long over a frame, as when it loads scenery, without its sensors
/// having failed. The avionics wait with it.
const HITCH: Duration = Duration::from_secs(1);
/// More time than this between two records was not flown, seconds: the clock was put forward,
/// or the simulation hurries more than anybody could follow.
const LONGEST_S: f64 = 1.0;
/// A reading older than this is of no use to anybody.
const STALE: Duration = Duration::from_secs(2);

/// The avionics, and what connects them with FlightGear.
pub(crate) struct Deck {
    suite: Suite,
    database: Box<dyn NavDb + Send>,
    sensing: Sensing,
    servos: Servos,
    course: Course,
    uptime_s: f64,
    /// They have been told the time since their power came on, and go by it.
    knows_time: bool,
    /// When the last record of use came.
    heard: Option<Instant>,
    /// What was sensed then.
    sensed: Sensed,
    /// Until when the avionics have gone on without records.
    alone_until: Instant,
    /// For how long they have since the last record, seconds.
    alone_s: f64,
    /// The buttons held on the yoke at the devices that show the panel.
    held: Yoke,
    /// What has failed aboard, or will once the avionics have been on for so long.
    failures: Failures,
}

impl std::fmt::Debug for Deck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Deck")
            .field("uptime_s", &self.uptime_s)
            .field("heard", &self.heard)
            .finish_non_exhaustive()
    }
}

impl Deck {
    /// The avionics as their power comes on at `now`, with the `memory` of the last time.
    /// What `fails` does so on every flight anew.
    #[must_use]
    pub fn new(
        memory: Option<Memory>,
        database: Box<dyn NavDb + Send>,
        fails: &[PlannedFailure],
        now: Instant,
    ) -> Self {
        let mut failures = Failures::default();
        for planned in fails {
            failures.fail_at(planned.failure, planned.after_s);
        }
        let aircraft = c172s(REGISTRATION);
        let suite = match memory {
            Some(memory) => Suite::remembering(aircraft, memory),
            None => Suite::new(aircraft),
        };
        Self {
            suite,
            database,
            sensing: Sensing::default(),
            servos: Servos::default(),
            course: Course::default(),
            uptime_s: 0.0,
            knows_time: false,
            heard: None,
            sensed: Sensed::default(),
            alone_until: now,
            alone_s: 0.0,
            held: Yoke::default(),
            failures,
        }
    }

    /// The avionics.
    #[must_use]
    pub const fn suite(&self) -> &Suite {
        &self.suite
    }

    /// The navigation database they use.
    #[must_use]
    pub fn database(&self) -> &dyn NavDb {
        self.database.as_ref()
    }

    /// Whether FlightGear has said nothing of use for longer than a frame may take.
    #[must_use]
    pub fn is_deaf(&self, now: Instant) -> bool {
        self.heard
            .is_none_or(|heard| now.saturating_duration_since(heard) > HITCH)
    }

    /// Does what a hand on the panel asks. What the avionics refuse they tell the crew.
    pub fn work(&mut self, action: CrewAction) {
        match action {
            CrewAction::Command(command) => self.command(command),
            CrewAction::Hold(yoke) => self.held = yoke,
        }
    }

    /// Gives the avionics a command from outside the panel, such as from its card.
    pub fn command(&mut self, command: Command) {
        if let Err(refusal) = self.suite.command(command, self.database.as_ref()) {
            debug!(?refusal, "the avionics refused a command");
        }
    }

    /// Steps the avionics on the `record` that came at `now`, and gives where the controls
    /// are to go, unless the pilot has them.
    pub fn hear(&mut self, record: &Record, now: Instant) -> Option<Controls> {
        // Without the time of the simulation nothing can be said of the record.
        let clock_s = record.clock_s()?;
        let deaf = self.is_deaf(now);
        let dt_s = match self.course.judge(clock_s, record.at(), deaf) {
            Moment::Late => return None,
            Moment::Paused if !deaf => {
                self.heard = Some(now);
                return None;
            }
            Moment::First => {
                info!("FlightGear's records come in");
                0.0
            }
            Moment::Elsewhere => {
                info!("another flight begins: the avionics are switched off and on");
                self.restart();
                0.0
            }
            Moment::Paused => 0.0,
            // They have lived through some of it already.
            Moment::After(after_s) => (after_s - self.alone_s).clamp(0.0, LONGEST_S),
        };
        if deaf {
            // Rates across the gap would be of nothing that was flown.
            self.sensing = Sensing::default();
            self.servos = Servos::default();
        }
        self.heard = Some(now);
        self.alone_s = 0.0;
        self.fly(record, dt_s)
    }

    /// Goes on at `now`, when no record has come. The avionics wait for one that is only
    /// late, and then find their sensors silent.
    pub fn go_on(&mut self, now: Instant) {
        if !self.is_deaf(now) {
            return;
        }
        let silence = self.heard.map(|heard| now.saturating_duration_since(heard));
        if self.alone_s == 0.0 {
            self.alone_until = self.heard.unwrap_or(self.alone_until);
            if silence.is_some() {
                warn!("nothing comes from FlightGear any more: the sensors have failed");
            }
        }
        let dt_s = now
            .saturating_duration_since(self.alone_until)
            .as_secs_f64();
        self.alone_until = now;
        self.alone_s += dt_s;
        self.uptime_s += dt_s;
        let sensed = match silence {
            Some(silence) if silence <= STALE => aged(&self.sensed, silence.as_secs_f64()),
            _ => Sensed {
                on_ground: self.sensed.on_ground,
                ..Sensed::default()
            },
        };
        let mut sensed = Sensed {
            uptime_s: self.uptime_s,
            ..sensed
        };
        self.failures.apply(&mut sensed);
        self.suite.step(sensed, dt_s, self.database.as_ref());
    }

    /// The time in seconds from 1970 that FlightGear told last, whether or not the avionics have
    /// a receiver that works.
    #[must_use]
    pub fn utc_s(&self) -> Option<i64> {
        self.sensed.utc_s.map(|utc_s| utc_s as i64)
    }

    /// That time, until the plans that were kept have been [looked up](Self::look_up_plans).
    #[must_use]
    pub fn first_utc_s(&self) -> Option<i64> {
        self.utc_s().filter(|_| !self.knows_time)
    }

    /// Looks the plans that were kept up, now that the database is known to be in force.
    pub fn look_up_plans(&mut self) {
        self.knows_time = true;
        self.suite.look_up_plans(self.database.as_ref());
    }

    /// Starts the avionics again, with another `database`.
    pub fn restart_with(&mut self, database: Box<dyn NavDb + Send>) {
        self.database = database;
        self.restart();
    }

    /// Takes the power from the avionics and gives it back, as for every new flight. They
    /// know what they do after any night in the hangar.
    fn restart(&mut self) {
        self.suite = self.suite.restarted();
        self.sensing = Sensing::default();
        self.servos = Servos::default();
        self.uptime_s = 0.0;
        self.knows_time = false;
    }

    fn fly(&mut self, record: &Record, dt_s: f64) -> Option<Controls> {
        self.uptime_s += dt_s;
        let yoke = both(self.held, yoke(record));
        let report = self.servos.report(yoke);
        let mut sensed = self.sensing.sense(record, report, self.uptime_s, dt_s);
        self.sensed.clone_from(&sensed);
        self.failures.apply(&mut sensed);
        self.fuelled(&sensed);
        self.suite.step(sensed, dt_s, self.database.as_ref());
        if dt_s == 0.0 {
            return None;
        }
        let asked = self.suite.afcs.servo_commands();
        let controls = Controls::of(record);
        self.servos
            .drive(&asked, yoke, (&self.suite.sensed, controls), dt_s)
    }

    /// Tells a fuel computer that was never set what is in the tanks, as whoever filled them
    /// did.
    fn fuelled(&mut self, sensed: &Sensed) {
        let tanks = sensed
            .engine
            .fuel_left_gal
            .zip(sensed.engine.fuel_right_gal);
        if let (false, Some((left, right))) = (self.suite.engine.fuel_set, tanks) {
            self.command(Command::Engine(EngineCommand::FuelRemaining(left + right)));
        }
    }
}

/// `sensed` as it was, `ago_s` seconds later.
fn aged(sensed: &Sensed, ago_s: f64) -> Sensed {
    Sensed {
        ages: Ages {
            air_s: ago_s,
            attitude_s: ago_s,
            standby_s: ago_s,
            gps_s: ago_s,
            engine_s: ago_s,
            nav_s: [ago_s; 2],
            servos_s: ago_s,
        },
        ..sensed.clone()
    }
}

/// The yoke with hands on it at the `panels` and in the `aircraft`.
fn both(panels: Yoke, aircraft: Yoke) -> Yoke {
    Yoke {
        disconnect: panels.disconnect || aircraft.disconnect,
        trim: if panels.trim == 0 {
            aircraft.trim
        } else {
            panels.trim
        },
    }
}
