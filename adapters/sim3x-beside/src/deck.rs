//! The avionics in an aircraft whose sensors are a simulator's records.
//!
//! Two clocks run here. As long as records come, the avionics live by the clock of the
//! simulation, which the records carry: it stands still in a pause and hurries when the
//! user has it hurry. When none comes any more they live by the clock on the wall, and
//! their readings grow old by it until every instrument is flagged.
//!
//! They live on the power of the simulator's aircraft. Without it the servos let go at once,
//! and soon after the avionics are off: dark, deaf to the crew, and started anew once the
//! power is back. The readings of a simulator may stand still then and look sound.

mod aboard;
mod aged;
mod alignment;
mod course;
mod hands;
mod pace;
mod satellites;

use std::time::{Duration, Instant};

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::failures::{Failure, Failures, PlannedFailure};
use sim3x_avionics::sensed::power::{Power, Supply};
use sim3x_avionics::sensed::{Sensed, Yoke};
use sim3x_avionics::suite::DisplayPower;
use sim3x_avionics::suite::afcs::{AfcsKey, EnvelopePush, ServoCommands};
use sim3x_avionics::suite::engine::EngineCommand;
use sim3x_avionics::suite::memory::Memory;
use sim3x_panel::CrewAction;
use sim3x_stations::on_the_panel_lux;
use tracing::{debug, info, warn};

use crate::receiver::Receiver;
use crate::{Answer, Equipment, Place};
use aged::aged;
use alignment::Alignment;
use course::{Course, Moment};
use hands::Hands;
use pace::Pace;

/// A simulator may take this long over a frame, as when it loads scenery, without its sensors
/// having failed. The avionics wait with it.
const HITCH: Duration = Duration::from_secs(1);
/// More time than this between two records was not flown, seconds: the clock was put forward,
/// or the simulation hurries more than anybody could follow.
const LONGEST_S: f64 = 1.0;
/// A reading older than this is of no use to anybody.
const STALE: Duration = Duration::from_secs(2);

/// The avionics, and the equipment `E` that connects them with a simulator's aircraft.
pub struct Deck<E> {
    /// What the simulator is called.
    simulator: &'static str,
    suite: Suite,
    database: Box<dyn NavDb + Send>,
    equipment: E,
    /// The servos have the controls.
    has_controls: bool,
    /// What the aircraft gives the avionics.
    power: Power,
    /// How far the attitude reference is, once the avionics have had power in this flight.
    alignment: Option<Alignment>,
    course: Course,
    /// When the avionics step.
    pace: Pace,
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
    /// They have waited since the last record for a simulator that said nothing.
    waited: bool,
    /// The hands on the yoke.
    hands: Hands,
    /// The aircraft's button for a go-around was held in the last record.
    goes_around: bool,
    /// What has failed aboard, or will once the avionics have been on for so long.
    failures: Failures,
    /// A crew sees the panel, and has its buttons.
    attended: bool,
    /// The receiver of the data link.
    receiver: Receiver,
}

impl<E> std::fmt::Debug for Deck<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Deck")
            .field("uptime_s", &self.uptime_s)
            .field("heard", &self.heard)
            .finish_non_exhaustive()
    }
}

impl<E: Equipment> Deck<E> {
    /// The avionics as their power comes on at `now`, with the `memory` of the last time,
    /// beside what is called `simulator`. What `fails` does so on every flight anew.
    #[must_use]
    pub fn new(
        simulator: &'static str,
        memory: Option<Memory>,
        database: Box<dyn NavDb + Send>,
        fails: &[PlannedFailure],
        now: Instant,
    ) -> Self {
        let mut failures = Failures::default();
        for planned in fails {
            failures.fail_at(planned.failure, planned.after_s);
        }
        let aircraft = aboard::aircraft();
        let suite = match memory {
            Some(memory) => Suite::remembering(aircraft, memory),
            None => Suite::new(aircraft),
        };
        Self {
            simulator,
            suite,
            database,
            equipment: E::default(),
            has_controls: false,
            power: Power::default(),
            alignment: None,
            course: Course::default(),
            pace: Pace::default(),
            uptime_s: 0.0,
            knows_time: false,
            heard: None,
            sensed: Sensed::default(),
            alone_until: now,
            alone_s: 0.0,
            waited: false,
            hands: Hands::default(),
            goes_around: false,
            failures,
            attended: true,
            receiver: Receiver::default(),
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

    /// Whether the simulator has said nothing of use for longer than a frame may take.
    #[must_use]
    pub fn is_deaf(&self, now: Instant) -> bool {
        self.heard
            .is_none_or(|heard| now.saturating_duration_since(heard) > HITCH)
    }

    /// Whether the servos have the controls, which are where they were moved to last.
    #[must_use]
    pub const fn has_controls(&self) -> bool {
        self.has_controls
    }

    /// Whether the aircraft has power for the avionics, as far as it has told.
    #[must_use]
    pub const fn has_power(&self) -> bool {
        self.power.is_on()
    }

    /// Does what a hand on the panel asks. What the avionics refuse they tell the crew; those
    /// without power say nothing.
    pub fn work(&mut self, action: CrewAction) {
        match action {
            CrewAction::Command(_) if !self.has_power() => {}
            CrewAction::Command(command) => self.command(command),
            CrewAction::Hold(yoke) => self.hands.hold(yoke),
            // The link keeps those for the card.
            CrewAction::Picture(_) => {}
        }
    }

    /// Gives the avionics a command from outside the panel, such as from its card.
    pub fn command(&mut self, command: Command) {
        if !self.has_power() || !self.failures.lets_through(&command, self.uptime_s) {
            return;
        }
        if let Err(refusal) = self.suite.command(command, self.database.as_ref()) {
            debug!(?refusal, "the avionics refused a command");
        }
    }

    /// Steps the avionics on the `record` that came at `now`, and gives where the controls
    /// are to go, unless the pilot has them.
    pub fn hear(&mut self, record: &E::Record, now: Instant) -> Option<E::Controls> {
        // Without the time of the simulation nothing can be said of the record.
        let clock_s = E::clock_s(record)?;
        let deaf = self.is_deaf(now);
        let dt_s = match self.course.judge(clock_s, E::at(record), deaf) {
            Moment::Late => return None,
            Moment::Paused if !deaf => {
                self.pause(now);
                return None;
            }
            Moment::First => {
                info!("{}'s records come in", self.simulator);
                0.0
            }
            Moment::Elsewhere => {
                info!("another flight begins: the avionics are switched off and on");
                self.power = Power::default();
                self.alignment = None;
                self.restart();
                // Its controls stand as they were set for it.
                self.equipment = E::default();
                0.0
            }
            Moment::Paused => 0.0,
            // It flew on, and they did not: no control follows from what they knew before.
            Moment::After(after_s) if self.waited && after_s > LONGEST_S => {
                self.equipment.rest();
                0.0
            }
            // They have lived through some of it already.
            Moment::After(after_s) => (after_s - self.alone_s).clamp(0.0, LONGEST_S),
        };
        if deaf {
            // Rates across the gap would be of nothing that was flown.
            self.equipment.rest();
        }
        self.heard = Some(now);
        self.waited = false;
        self.alone_s = 0.0;
        let controls = self.fly(record, dt_s);
        self.has_controls = controls.is_some();
        controls
    }

    /// Stands still at `now` with the simulation. One that was silent has to send a record
    /// before its sensors are believed again.
    pub fn pause(&mut self, now: Instant) {
        if self.is_deaf(now) {
            self.go_on(now);
        } else {
            self.heard = Some(now);
            self.has_controls = false;
        }
    }

    /// [Stands still](Self::pause) at `now` for a simulator that says nothing, though it is there.
    pub fn wait(&mut self, now: Instant) {
        self.waited = true;
        self.pause(now);
    }

    /// Goes on at `now`, when no record has come. The avionics wait for one that is only
    /// late, and then find their sensors silent. Those without power find nothing.
    pub fn go_on(&mut self, now: Instant) {
        if !self.is_deaf(now) {
            return;
        }
        self.has_controls = false;
        self.hands.forget();
        if !self.has_power() {
            return;
        }
        let silence = self.heard.map(|heard| now.saturating_duration_since(heard));
        if self.alone_s == 0.0 {
            self.alone_until = self.heard.unwrap_or(self.alone_until);
            if silence.is_some() {
                warn!(
                    "nothing comes from {} any more: the sensors have failed",
                    self.simulator
                );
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
                light_bus: self.sensed.light_bus,
                cockpit_lux: self.sensed.cockpit_lux,
                ..Sensed::default()
            },
        };
        let mut sensed = Sensed {
            uptime_s: self.uptime_s,
            ..sensed
        };
        self.failures.apply(&mut sensed);
        self.go_through(sensed, dt_s);
    }

    /// Tells whether any device shows the panel now. Protection pushes at nobody who cannot see
    /// why, and has no button against it.
    pub const fn attend(&mut self, attended: bool) {
        self.attended = attended;
    }

    /// Where the simulator is to be asked for its air now, for the data link's weather.
    pub(crate) fn asks_air(&mut self) -> Option<Place> {
        self.receiver.asks()
    }

    /// Takes what the simulator told of its air.
    pub(crate) fn hear_air(&mut self, answer: Answer) {
        self.receiver.hear(answer);
    }

    /// Lets go of the controls for good, and gives what is still to be sent for that.
    pub fn let_go(&mut self) -> Option<E::Controls> {
        self.equipment.let_go()
    }

    /// The time in seconds from 1970 that the simulator told last, whether or not the avionics have
    /// a receiver that works.
    #[must_use]
    pub fn utc_s(&self) -> Option<i64> {
        self.sensed.utc_s.map(|utc_s| utc_s as i64)
    }

    /// That time, until the plans that were kept have been [looked up](Self::look_up_plans).
    /// Avionics without power are told it when they come on.
    #[must_use]
    pub fn first_utc_s(&self) -> Option<i64> {
        self.utc_s()
            .filter(|_| !self.knows_time && self.has_power())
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
        self.pace.restart();
        self.equipment.rest();
        self.receiver = Receiver::default();
        self.has_controls = false;
        self.uptime_s = 0.0;
        self.knows_time = false;
    }

    fn fly(&mut self, record: &E::Record, dt_s: f64) -> Option<E::Controls> {
        self.uptime_s += dt_s;
        let mut grip = self.hands.take(E::yoke(record), E::disconnects(record));
        for yoke in [&mut grip.held, &mut grip.pressed] {
            *yoke = self.failures.yoke(*yoke, self.uptime_s);
        }
        let held = std::mem::replace(&mut self.goes_around, E::goes_around(record));
        let goes_around = self.goes_around && !held;
        let mut sensed = self.sense(record, grip.pressed, dt_s);
        self.sensed.clone_from(&sensed);
        // By what the bus has, whatever becomes of the voltmeter.
        let supply = self.power.follow(sensed.engine.volts, dt_s);
        let dt_s = match supply {
            Supply::Works => dt_s,
            Supply::Dips => {
                sensed.servos.available = false;
                dt_s
            }
            Supply::Fails => {
                self.darken();
                return self.slacken(record, dt_s);
            }
            Supply::Returns => {
                info!("the avionics have power again and start");
                self.failures.start_again(self.uptime_s);
                self.restart();
                self.alignment = Some(Alignment::powered_up());
                sensed = self.sense(record, grip.pressed, 0.0);
                0.0
            }
        };
        let on_ground = sensed.on_ground;
        self.alignment
            .get_or_insert_with(|| Alignment::found(on_ground))
            .step(&mut sensed, dt_s);
        // An attitude that is still to be found is not there in a silence either.
        (self.sensed.attitude, self.sensed.aligning) = (sensed.attitude, sensed.aligning);
        self.sensed.standby = sensed.standby;
        self.receive(&mut sensed, dt_s);
        self.failures.apply(&mut sensed);
        self.fuelled(&sensed);
        if grip.disconnects {
            // Before the step, in which a button that is held takes the autopilot off: the
            // press that does so does not silence the alert of it.
            self.command(Command::Afcs(AfcsKey::Disconnect));
        }
        self.take_key(E::has_rival(record));
        if goes_around {
            self.command(Command::Afcs(AfcsKey::TakeoffGoAround));
        }
        if !self.go_through(sensed, dt_s) {
            self.hands.keep(grip.pressed);
        }
        if dt_s == 0.0 {
            return None;
        }
        if supply == Supply::Dips {
            return self.slacken(record, dt_s);
        }
        let mut asked = self.suite.afcs.servo_commands();
        if !self.attended {
            asked.push = EnvelopePush::default();
        }
        // Nobody knows for how long one was held that is free again, so it moves no trim.
        self.equipment
            .drive(record, &asked, grip.held, &self.suite.sensed, dt_s)
    }

    /// What the equipment senses, the satellites by which it knows its place, and the daylight.
    fn sense(&mut self, record: &E::Record, yoke: Yoke, dt_s: f64) -> Sensed {
        let mut sensed = self.equipment.sense(record, yoke, self.uptime_s, dt_s);
        let place = sensed.gps.as_ref().zip(sensed.utc_s);
        sensed.satellites =
            place.map_or_else(Vec::new, |(fix, utc_s)| satellites::in_view(fix, utc_s));
        // The sun shines on the panel wherever it is, with a receiver that works or without.
        let lit = E::at(record).zip(sensed.utc_s);
        sensed.cockpit_lux = lit.map(|(at, utc_s)| on_the_panel_lux(at, utc_s));
        sensed.with_estimated_accuracy()
    }

    /// Adds what the data link receives to what is `sensed`.
    fn receive(&mut self, sensed: &mut Sensed, dt_s: f64) {
        let is_deaf = self
            .failures
            .failed(self.uptime_s)
            .any(Failure::stops_weather);
        let database = self.database.as_ref();
        self.receiver.receive(sensed, is_deaf, dt_s, database);
        // It is still there while a record is late.
        self.sensed.weather.clone_from(&sensed.weather);
        self.sensed.data_link.clone_from(&sensed.data_link);
    }

    /// Has servos without power let go, and gives what that still moves: a push at the trims is
    /// taken back.
    fn slacken(&mut self, record: &E::Record, dt_s: f64) -> Option<E::Controls> {
        if dt_s == 0.0 {
            return None;
        }
        let (nobody, nothing) = (Yoke::default(), Sensed::default());
        self.equipment
            .drive(record, &ServoCommands::default(), nobody, &nothing, dt_s)
    }

    /// The avionics without power: the panel is dark, and time stands still for them. What
    /// they had in mind is gone when they [start again](Self::restart).
    fn darken(&mut self) {
        if self.suite.status.display == DisplayPower::Off {
            return;
        }
        info!("the avionics have no power: the panel is dark until it comes back");
        let sensed = Sensed {
            uptime_s: self.uptime_s,
            on_ground: self.sensed.on_ground,
            display_unpowered: true,
            ..Sensed::default()
        };
        self.suite.step(sensed, 0.0, self.database.as_ref());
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
