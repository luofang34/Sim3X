//! The avionics as the simulator holds them.

mod readings;
mod route;

use std::rc::Rc;
use std::sync::Arc;

use avionics_simulate::ElectricSignals;
use sim_avionics_bay::{
    Fault, Ground, InstalledAvionics, LampLight, PanelKey, PowerOn, Readings, RoutePoint,
    ServoDemand,
};
use sim_core::{TICKS_PER_SECOND, TickSpan};
use sim3x::face::{Handle, Move};
use sim3x_aircraft::{Cockpit, Installation, LightWiring, servo_demand};
use sim3x_avionics::command::{Command, NavCommand, Select};
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::sensed::failures::{Failure, Listed};
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral};
use sim3x_avionics::suite::nav::NavSource;
use sim3x_avionics::{Refusal, Suite};
use sim3x_navdata::Sim3xNavDb;
use sim3x_panel::CrewAction;
use sim3x_stack::{Fitting, Stack, Stations};
use tracing::{debug, error, info};

use crate::aboard::{Aboard, both};
use crate::controls::{BuiltIn, OnAudioPanel, OnUnits, lamps};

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
    /// The knobs and keys that the aircraft has built in.
    built_in: BuiltIn,
    /// Those of the audio panel.
    on_audio: OnAudioPanel,
    /// Those of the units beside the display.
    on_units: OnUnits,
    /// Where the aircraft tells of the buses they live on.
    buses: ElectricSignals,
    /// The lamps of the mode controller and the audio panel, as the last step left them.
    lamps: lamps::Lit,
    /// Steps since it was switched on.
    steps: u64,
}

impl FlightDeck {
    pub(crate) fn on(
        aboard: Rc<Aboard>,
        (suite, beside, lights): (Suite, Fitting, LightWiring),
        database: Arc<Sim3xNavDb>,
        power: PowerOn,
    ) -> Self {
        let PowerOn {
            on_for_s,
            ground,
            signals,
            ..
        } = power;
        let mut installation = Installation::new(suite, on_for_s);
        installation.lights = lights;
        if let Err(refused) = installation.fit_units(&beside, &aboard.kept()) {
            error!(
                ?refused,
                "the units beside the display cannot begin with what it remembers of them"
            );
        }
        installation.remember_plans(aboard.plans());
        for planned in &aboard.options.failures {
            let from_s = on_for_s + planned.after_s;
            installation.failures.fail_at(planned.failure, from_s);
        }
        let buses = ElectricSignals::new(&signals);
        for untold in buses.untold() {
            debug!(
                ?untold,
                "the aircraft does not tell of its electrical system in full"
            );
        }
        Self {
            installation,
            database,
            ground,
            aboard,
            knows_time: false,
            built_in: BuiltIn::told(&signals),
            on_audio: OnAudioPanel::told(&signals),
            on_units: OnUnits::told(&beside, &signals),
            buses,
            lamps: lamps::DARK,
            steps: 0,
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

    /// The units beside the display.
    pub(crate) const fn units(&self) -> &Stack {
        self.installation.stack()
    }

    /// What the databases last told the navigator among them.
    pub(crate) const fn stations(&self) -> &Stations {
        self.installation.stations()
    }

    /// The same for a hand that works one of them past the simulator's controls.
    pub(crate) const fn units_mut(&mut self) -> &mut Stack {
        self.installation.stack_mut()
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

    /// How many steps they have taken, which a host tells by that they go on.
    pub(crate) const fn steps(&self) -> u64 {
        self.steps
    }

    /// What the crew did with the knobs and keys of the cockpit since this was last called.
    pub(crate) fn take_hands(&mut self) -> Vec<(Handle, Move)> {
        self.built_in.take()
    }

    /// The buttons the crew holds on the yoke, on that of the cockpit or on a panel.
    #[must_use]
    pub fn yoke(&self) -> Yoke {
        both(self.built_in.yoke(), self.aboard.yoke())
    }

    /// Does `command`.
    ///
    /// # Errors
    ///
    /// Returns why the avionics refused; they have told the crew.
    pub fn command(&mut self, command: Command) -> Result<(), Refusal> {
        self.installation.command(command, self.database.as_ref())
    }

    /// Does what a hand on a panel asks for, whichever panel it is.
    pub fn work(&mut self, action: CrewAction) {
        match action {
            CrewAction::Command(command) => self.ask(command),
            CrewAction::Hold(yoke) => self.aboard.hold(yoke),
            // The link keeps those for the card.
            CrewAction::Picture(_) => {}
        }
    }

    /// Does `command` if it reaches the avionics, which tell the crew when they cannot.
    pub(crate) fn ask(&mut self, command: Command) {
        if !self.installation.lets_through(&command) {
            return;
        }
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
        self.steps = self.steps.wrapping_add(1);
        if self.built_in.step(readings.signals) {
            self.ask(Command::Afcs(AfcsKey::TakeoffGoAround));
        }
        for moved in self.on_audio.moved(readings.signals) {
            self.ask(Command::Radio(moved));
        }
        let units = self.installation.stack_mut();
        self.on_units.step(readings.signals, units);
        let pressed = both(self.built_in.yoke(), self.aboard.take_pressed());
        let pressed = self.installation.yoke(pressed);
        let traffic = readings::heard(readings.traffic);
        let electrics = self.buses.read(readings.signals);
        let cockpit = Cockpit {
            // The simulator has a key for the pilot alone, and nobody else on the air.
            push_to_talk: [self.aboard.talks(), false],
            clear_is_held: self.on_units.clear_is_held(),
            standby_power_is_held: self.on_units.standby_power_is_held(),
            standby_knob_is_held: self.on_units.standby_knob_is_held(),
            ..Cockpit::default()
        };
        let hands = (pressed, cockpit);
        let given = readings::of_the_simulator(readings, traffic, electrics, hands);
        let database = self.database.as_ref();
        let asked = self.installation.step(given, database, PERIOD.as_seconds());
        self.knows_time &= !self.installation.has_started();
        // The time comes from the satellites, so there is none before the first fix.
        let utc_s = self.suite().sensed.utc_s.filter(|_| !self.knows_time);
        if let Some(utc_s) = utc_s {
            self.learn_time(utc_s as i64);
        }
        let units = &self.installation;
        self.lamps = lamps::lit(&units.mode_lamps(), &units.audio_lamps());
        // Nobody knows for how long one was held that is free again, so it moves no trim.
        servo_demand(&asked, self.installation.yoke(self.yoke()))
    }

    fn lamps(&self) -> &[LampLight] {
        &self.lamps
    }

    fn copy(&self) -> Box<dyn InstalledAvionics> {
        Box::new(self.clone())
    }

    fn switch_off(&mut self) {
        self.aboard.put_to_sleep(self.suite(), self.units());
    }

    fn route(&self) -> Option<Vec<RoutePoint>> {
        Some(route::entered(self.suite()))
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

    fn take_autopilot(&mut self) -> bool {
        if !self.suite().afcs.is_engaged() {
            self.ask(Command::Afcs(AfcsKey::Autopilot));
        }
        self.ask(Command::Nav(NavCommand::Source(NavSource::Gps)));
        if self.suite().afcs.lateral() != Some(Lateral::Gps) {
            self.ask(Command::Afcs(AfcsKey::Navigation));
        }
        self.suite().afcs.is_engaged()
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

    fn hold_talk_key(&mut self, held: bool) {
        self.aboard.talk(held);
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
