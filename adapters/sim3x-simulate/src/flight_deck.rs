//! The avionics as the simulator holds them.

mod readings;
mod route;

use std::rc::Rc;
use std::sync::Arc;

use sim_avionics_bay::{
    Fault, Ground, InstalledAvionics, PanelKey, PowerOn, Readings, RoutePoint, ServoDemand,
};
use sim_core::{TICKS_PER_SECOND, TickSpan};
use sim3x_aircraft::{Installation, servo_demand};
use sim3x_avionics::command::{Command, NavCommand, Select};
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::sensed::failures::{Failure, Listed};
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral};
use sim3x_avionics::suite::nav::NavSource;
use sim3x_avionics::{Refusal, Suite};
use sim3x_navdata::Sim3xNavDb;
use sim3x_panel::CrewAction;
use tracing::{debug, info};

use crate::aboard::Aboard;

/// The avionics' step.
const PERIOD: TickSpan = TickSpan::from_ticks(TICKS_PER_SECOND / 50);
/// A turn of the heading bug by one press of a key.
const KEY_HEADING_DEG: i32 = 5;

/// The flight deck with its power on, in the aircraft flown.
#[derive(Clone)]
pub struct FlightDeck {
    pub(crate) installation: Installation,
    database: Arc<Sim3xNavDb>,
    /// The ground of the world it is in, which its navigation data has the heights of.
    ground: Ground,
    pub(crate) aboard: Rc<Aboard>,
    /// It has been told the time since it was switched on.
    knows_time: bool,
}

impl FlightDeck {
    pub(crate) fn on(
        aboard: Rc<Aboard>,
        suite: Suite,
        database: Arc<Sim3xNavDb>,
        power: PowerOn,
    ) -> Self {
        let PowerOn { on_for_s, ground } = power;
        let mut installation = Installation::new(suite, on_for_s);
        for planned in &aboard.options.failures {
            let from_s = on_for_s + planned.after_s;
            installation.failures.fail_at(planned.failure, from_s);
        }
        Self {
            installation,
            database,
            ground,
            aboard,
            knows_time: false,
        }
    }

    /// Goes by the time told first after the power came on: only now is it known which airports
    /// are in force, and what the plans that were kept are to be looked up in. A cycle that
    /// begins in flight changes nothing: the avionics keep what they began with.
    fn learn_time(&mut self, utc_s: i64) {
        self.knows_time = true;
        if self.aboard.learn_time(utc_s, &self.database) {
            info!("the panel has the airports that are in force on the day of the flight");
            self.database = self.aboard.read_database(&self.ground);
        }
        self.installation
            .suite
            .look_up_plans(self.database.as_ref());
    }

    /// Starts the avionics again with the navigation data that is on the disk now. What is
    /// wired to them keeps its power: the sensors, the standby instrument, and what has failed.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn start_again(&mut self) {
        self.database = self.aboard.read_database(&self.ground);
        let suite = &mut self.installation.suite;
        *suite = suite.restarted();
        self.knows_time = false;
    }

    /// The avionics.
    #[must_use]
    pub const fn suite(&self) -> &Suite {
        &self.installation.suite
    }

    /// The navigation data they look places up in.
    #[must_use]
    pub fn database(&self) -> &Sim3xNavDb {
        &self.database
    }

    /// The same, for those who have to know when it is another.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) const fn shared_database(&self) -> &Arc<Sim3xNavDb> {
        &self.database
    }

    /// The buttons the crew holds on the yoke.
    #[must_use]
    pub fn yoke(&self) -> Yoke {
        self.aboard.yoke.get()
    }

    /// Does `command`.
    ///
    /// # Errors
    ///
    /// Returns why the avionics refused; they have told the crew.
    pub fn command(&mut self, command: Command) -> Result<(), Refusal> {
        self.installation
            .suite
            .command(command, self.database.as_ref())
    }

    /// Does what a hand on a panel asks for, whichever panel it is.
    pub fn work(&mut self, action: CrewAction) {
        match action {
            CrewAction::Command(command) => self.ask(command),
            CrewAction::Hold(yoke) => self.aboard.yoke.set(yoke),
        }
    }

    /// Does `command`; the avionics tell the crew when they cannot.
    fn ask(&mut self, command: Command) {
        if let Err(refusal) = self.command(command) {
            debug!(?refusal, "the avionics refused a command");
        }
    }
}

impl InstalledAvionics for FlightDeck {
    fn period(&self) -> TickSpan {
        PERIOD
    }

    fn step(&mut self, readings: &Readings<'_>) -> ServoDemand {
        if !self.knows_time {
            self.learn_time(readings.utc.unix_seconds() as i64);
        }
        let yoke = self.yoke();
        let traffic = readings::heard(readings.traffic);
        let given = readings::of_the_simulator(readings, traffic, yoke);
        let database = self.database.as_ref();
        let asked = self.installation.step(given, database, PERIOD.as_seconds());
        servo_demand(&asked, yoke)
    }

    fn copy(&self) -> Box<dyn InstalledAvionics> {
        Box::new(self.clone())
    }

    fn switch_off(&mut self) {
        self.aboard.put_to_sleep(self.suite());
    }

    fn route(&self) -> Vec<RoutePoint> {
        route::entered(self.suite())
    }

    fn offer_route(&mut self, points: &[RoutePoint]) {
        for command in route::withdrawn(self.suite()) {
            self.ask(command);
        }
        if !points.is_empty() && !route::is_in_use(self.suite(), points) {
            self.ask(route::offered(points, self.database.as_ref()));
        }
    }

    fn active_point(&self) -> Option<usize> {
        let fms = &self.suite().fms;
        fms.plan.point_flown_to(fms.active_index()?)
    }

    fn take_autopilot(&mut self) {
        if !self.suite().afcs.engaged {
            self.ask(Command::Afcs(AfcsKey::Autopilot));
        }
        self.ask(Command::Nav(NavCommand::Source(NavSource::Gps)));
        if self.suite().afcs.lateral != Lateral::Gps {
            self.ask(Command::Afcs(AfcsKey::Nav));
        }
    }

    fn press(&mut self, key: PanelKey) {
        let select = match key {
            PanelKey::Autopilot => return self.ask(Command::Afcs(AfcsKey::Autopilot)),
            PanelKey::HeadingLeft => Select::TurnHeading(-KEY_HEADING_DEG),
            PanelKey::HeadingRight => Select::TurnHeading(KEY_HEADING_DEG),
            PanelKey::HeadingSync => Select::HeadingToCurrent,
            PanelKey::BaroDown => Select::TurnBaro(-1),
            PanelKey::BaroUp => Select::TurnBaro(1),
            PanelKey::BaroLocal => Select::BaroForField,
        };
        self.ask(Command::Select(select));
    }

    fn faults(&self) -> Vec<Fault> {
        let on_for_s = self.suite().sensed.uptime_s;
        let failed: Vec<Failure> = self.installation.failures.failed(on_for_s).collect();
        let fault = |listed: &Listed| Fault {
            id: listed.name.to_owned(),
            name: listed.title.to_owned(),
            active: failed.contains(&listed.failure),
        };
        let switches = self.installation.failures.switches(&self.suite().aircraft);
        switches.map(|(listed, _)| fault(listed)).collect()
    }

    fn switch_fault(&mut self, id: &str, active: bool) -> bool {
        let failure = Failure::named(id);
        failure.is_some_and(|failure| failure.is_aboard(&self.suite().aircraft))
            && self.installation.failures.switch(id, active)
    }
}
