//! The units beside the display that the aircraft has.

use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::sensed::units::{RadioUnits, TransponderFault};
use sim3x_avionics::suite::fms::Catalog;
use sim3x_avionics::suite::radios::Operation;
use sim3x_lines::{Radio, Refused, SupplyInput};
use sim3x_stack::{Feeds, Fitting, Kept, Stack, Stations, ToNavigator, ToStandby, Told};

use super::{Installation, Primary, Readings, cockpit_lux};
use crate::lights::Following;
use crate::satellites;
use crate::voice::Tuned;

/// The supply of every unit on a bus of `volts`.
pub(super) fn feeds(volts: Option<f64>) -> Feeds {
    Feeds::all(volts.map_or(SupplyInput::NotTold, SupplyInput::Volts))
}

impl Installation {
    /// Puts the units of `fitting` beside the display, with what they have `kept`. Without them the
    /// display has everything within itself.
    ///
    /// # Errors
    ///
    /// Returns what no unit can have of that which the display had last. Then all is as it was.
    pub fn fit_units(&mut self, fitting: &Fitting, kept: &Kept) -> Result<(), Refused> {
        self.stack = Stack::new(fitting, kept, &self.suite.radios)?;
        Ok(())
    }

    /// The navigator among them has these `plans` in its memory, with the waypoints of the crew as
    /// the display has them. Nothing happens without the unit.
    pub fn remember_plans(&mut self, plans: Catalog) {
        let crew = &self.suite.fms.user_points;
        self.stack.remember_plans(plans, crew);
    }

    /// The units beside the display.
    #[must_use]
    pub const fn stack(&self) -> &Stack {
        &self.stack
    }

    /// What the databases last told the navigator among them.
    #[must_use]
    pub const fn stations(&self) -> &Stations {
        &self.stations
    }

    /// The same for hands that work them.
    pub const fn stack_mut(&mut self) -> &mut Stack {
        &mut self.stack
    }

    /// Does `command` of the crew. What a unit beside the display has to do is asked of it.
    ///
    /// # Errors
    ///
    /// Returns why it was not done.
    pub fn command(&mut self, command: Command, db: &dyn NavDb) -> Result<(), Refusal> {
        self.suite.command_with(command, db, &mut self.stack)
    }

    /// The units go on while the display is dark. Nothing reaches them but their supplies, and the
    /// `standby` display what it measures itself.
    pub(super) fn starve(
        &mut self,
        feeds: Feeds,
        standby: ToStandby,
        readings: &Readings<'_>,
        dt_s: f64,
    ) {
        // Where a dimmer stands meanwhile is of no account when they come back.
        self.following = Following::default();
        let mut sensed = Sensed {
            uptime_s: self.uptime_s,
            display_unpowered: true,
            cockpit_lux: Some(cockpit_lux(&readings.sensors)),
            ..Sensed::default()
        };
        let told = Told {
            standby,
            ..Told::only(feeds)
        };
        self.stack.step(&told, &self.failures, &mut sensed, dt_s);
    }

    /// What the data link takes in of `readings`: its receiver is in the transponder, and off
    /// with it.
    pub(super) fn received<'a>(&self, mut readings: Readings<'a>) -> Readings<'a> {
        if self.stack.transponder().is_some_and(|unit| !unit.is_on()) {
            readings.ground_weather = None;
        }
        readings
    }

    /// What each radio is on.
    pub(super) fn tuned(&self) -> [Tuned; 2] {
        [
            (Radio::First, self.stack.navigator().is_some()),
            (Radio::Second, self.stack.second_radio().is_some()),
        ]
        .map(|(radio, says_itself)| Tuned {
            listening: self.stack.listening(radio, &self.suite.radios),
            says_itself,
        })
    }

    /// What of `readings` reaches the units, with the keys to `talk` that lead to each radio, what
    /// the `primary` units say and what the database has for the navigator and the second radio.
    pub(super) fn told(
        &mut self,
        readings: &Readings<'_>,
        talk: [[bool; 2]; 2],
        primary: &Primary,
        db: &dyn NavDb,
    ) -> Told {
        let [_, second] = self.tuned();
        let [course_deg, _] = self.suite.selections.course_deg;
        let (antenna, around) = (&readings.sensors.antenna, readings.sensors.around);
        let monitored = second.listening.nav_standby_khz;
        let flown = &self.suite.fms.navigator.flown;
        let clock_utc_s = primary.clock_utc_s;
        let mut navigator = ToNavigator {
            clock_utc_s,
            selected_course_deg: Some(course_deg),
            plan: self.stack.plan(&self.suite),
            catalog: self.stack.catalog(&self.suite),
            leg: self.stack.leg(&self.suite),
            shared_plans: self.stack.shared_plans(&self.suite),
            course_source: self.stack.course_source(&self.suite),
            variation_deg: Some(self.suite.flight.variation_deg),
            sensors: self.stack.sensors(&self.suite),
            user_store: self.stack.user_store(&self.suite),
            hazards: self.stack.hazards(&self.suite),
            dimmer: self.following.navigator(),
            ..ToNavigator::default()
        };
        if let Some(unit) = self.stack.navigator() {
            (navigator.page, navigator.found) =
                self.stations
                    .page(&self.stack, &self.suite, clock_utc_s, db);
            navigator.safe = self.stations.safe_heights(unit, flown, db);
            if let Some(plan) = &mut navigator.plan {
                self.stations.clear_trip(&self.stack, &self.suite, plan, db);
            }
            navigator.legs = self.stations.legs(&self.stack, &self.suite, db);
            navigator.airspaces = self.stations.airspaces(unit, db);
            if let Some(asked) = unit.asks_sky() {
                navigator = navigator.predicting(asked, &satellites::predicted(asked));
            }
        }
        let second_radio = self.stack.second_radio();
        let second_radio = second_radio
            .map(|unit| {
                self.second_stations
                    .answer(unit, self.stack.navigator(), db)
            })
            .unwrap_or_default();
        Told {
            talk,
            nav_standby: self.receivers.receive_standby(monitored, antenna, around),
            clear_is_down: readings.cockpit.clear_is_held,
            navigator: navigator.seeing(&primary.satellites),
            second_radio,
            ..Told::only(feeds(None))
        }
    }

    /// What the display is told of the units that are no radios: of the transponder, which is wired
    /// to the air data and attitude unit, so that this one `speaks` for it or nobody does, and of
    /// the audio panel, to which the talk keys lead.
    pub(super) fn other_units(
        &mut self,
        readings: &Readings<'_>,
        on_ground: bool,
        speaks: bool,
    ) -> RadioUnits {
        RadioUnits {
            transponder: (!speaks).then_some(TransponderFault::Silent),
            replying: self.replying(readings, on_ground),
            talk_keys: readings.cockpit.push_to_talk,
            ..RadioUnits::default()
        }
    }

    /// Whether the transponder begins to answer a radar.
    fn replying(&mut self, readings: &Readings<'_>, on_ground: bool) -> bool {
        let operation = match self.stack.transponder() {
            Some(own) => own.operation().map(answers),
            None => Some(self.suite.radios.transponder.operation(on_ground)),
        };
        let (antenna, around) = (&readings.sensors.antenna, readings.sensors.around);
        self.answering
            .begins(operation.unwrap_or(Operation::Standby), antenna, around)
    }
}

/// What a transponder of its own does, in the display's terms.
const fn answers(operation: sim3x_transponder::Operation) -> Operation {
    match operation {
        sim3x_transponder::Operation::Standby => Operation::Standby,
        sim3x_transponder::Operation::On => Operation::On,
        sim3x_transponder::Operation::Ground => Operation::Ground,
        sim3x_transponder::Operation::Altitude => Operation::Altitude,
    }
}
