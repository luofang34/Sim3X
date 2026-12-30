//! What reaches the unit.

use sim3x_lines::{ComChannel, Direction, Height, NavSignal, PressureAltitude};

use crate::database::{Card, DATABASES, Databases};
use crate::info::Facts;
use crate::nearest::Airspaces;
use crate::plan::{Airways, Catalog, CourseSource, Leg, LegMore, LegsAsked, Places, Plan, Preview};
use crate::position::Satellites;
use crate::procedures::ProcedureAnswer;
use crate::setup::CONNECTED;
use crate::stations::{Answer, Found};
use crate::user::UserAnswer;

/// Everything the unit is told in one step. What is absent here is missing, whatever was there
/// a step before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    /// It has its supply. Whoever has the supply judges its volts and rides through short
    /// gaps.
    pub is_fed: bool,
    /// The radio for speech has its own (NFL-020).
    pub is_com_fed: bool,
    /// The card in the slot.
    pub card: Option<Card>,
    /// What the receiver for satellites tells.
    pub satellites: Satellites,
    /// The magnetic heading, from the display.
    pub heading: Option<Direction>,
    /// The pressure altitude, from the display.
    pub pressure_altitude: Option<PressureAltitude>,
    /// The course that is selected at the display.
    pub selected_course: Option<Direction>,
    /// The talk key is held.
    pub talks: bool,
    /// What its receivers get.
    pub received: Reception,
    /// What the databases answer to what the unit asks.
    pub answer: Option<Answer>,
    /// The nearest stations with the frequencies that it looks up.
    pub found: [Option<Found>; 4],
    /// The flight plan, from the row on that the unit wants. None while nobody flies by one.
    pub plan: Option<Plan>,
    /// The plans in memory, from the one on that the unit wants, while it
    /// [looks at them](crate::Navigator::looks_at_catalog). None while nobody flies by a plan.
    pub catalog: Option<Catalog>,
    /// The leg of the plan that is flown.
    pub leg: Option<Leg>,
    /// The answer to [`Navigator::asks_legs`](crate::Navigator::asks_legs).
    pub legs: [Option<LegMore>; LegsAsked::COUNT],
    /// What comes from the display that shares its plans.
    pub shared_plans: SharedPlans,
    /// What the course indicator shows of this unit. None while it shows another one.
    pub course_source: Option<CourseSource>,
    /// What the databases answer to the waypoint that it looks for.
    pub places: Option<Places>,
    /// What they answer to the list for an airway that it wants.
    pub airways: Option<Airways>,
    /// The picture of the plan or of an airway that it wants.
    pub preview: Option<Preview>,
    /// The airspaces that it [watches](crate::Navigator::watches_airspaces).
    pub airspaces: Option<Airspaces>,
    /// The magnetic variation where the aircraft is.
    pub variation: Variation,
    /// What the display tells of its sensors.
    pub sensors: Sensors,
    /// How high the ground around the aircraft and its way wants it to be, while the unit
    /// [shows that](crate::Navigator::shows_safe_heights).
    pub safe: SafeHeights,
    /// The databases that do not go together. What counts as that no document at hand tells, so
    /// whoever has them decides.
    pub conflicts: Databases,
    /// Whether each of the units in the setup answers.
    pub answers: [bool; CONNECTED],
    /// What tells how bright the picture has to be.
    pub light: Light,
    /// The answer to [`Navigator::asks_about`](crate::Navigator::asks_about).
    pub facts: Option<Facts>,
    /// The answer to [`Navigator::asks_procedures`](crate::Navigator::asks_procedures).
    pub procedure_answer: Option<ProcedureAnswer>,
    /// The answer to [`Navigator::asks_user`](crate::Navigator::asks_user).
    pub user: Option<UserAnswer>,
    /// What is wrong with the unit.
    pub faults: Faults,
}

impl Inputs {
    /// A unit with its supply or without that is told nothing else, and has nothing wrong.
    pub const fn only(is_fed: bool) -> Self {
        Self {
            is_fed,
            is_com_fed: is_fed,
            card: None,
            satellites: Satellites::NONE,
            heading: None,
            pressure_altitude: None,
            selected_course: None,
            talks: false,
            received: Reception::NONE,
            answer: None,
            found: [None; 4],
            plan: None,
            catalog: None,
            leg: None,
            legs: [None; LegsAsked::COUNT],
            shared_plans: SharedPlans::Silent,
            course_source: None,
            places: None,
            airways: None,
            preview: None,
            airspaces: None,
            facts: None,
            procedure_answer: None,
            variation: Variation::NONE,
            sensors: Sensors::NONE,
            safe: SafeHeights::NONE,
            conflicts: [None; DATABASES],
            answers: [false; CONNECTED],
            light: Light::NONE,
            user: None,
            faults: Faults::NONE,
        }
    }
}

/// The magnetic variation at a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Variation {
    /// It in degrees, east positive. None while the place is not known.
    pub deg: Option<f64>,
    /// The tables say that it is not to be relied on there.
    pub is_unsure: bool,
}

impl Variation {
    /// Nobody knows where the aircraft is.
    pub const NONE: Self = Self {
        deg: None,
        is_unsure: false,
    };
}

/// What comes from the display in the same panel that shares its plans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SharedPlans {
    /// Nothing: it has no power, or the line is broken.
    #[default]
    Silent,
    /// It has no plan that the unit has not.
    InStep,
    /// It has one that the unit has not taken.
    Offered,
}

/// What the receivers of the unit get.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reception {
    /// The channels for speech on which somebody is heard.
    pub com: [Option<ComChannel>; 2],
    /// What the receiver for navigation gets.
    pub nav: Option<NavSignal>,
}

impl Reception {
    /// Nothing is on the air.
    pub const NONE: Self = Self {
        com: [None; 2],
        nav: None,
    };
}

/// What tells how bright the picture has to be, each as a share of its full light.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Light {
    /// What suits the light in the cockpit at the sensor.
    pub sensor: Option<f64>,
    /// The dimmer of the panel, while there is one and it is active.
    pub dimmer: Option<f64>,
}

impl Light {
    /// Neither tells anything.
    pub const NONE: Self = Self {
        sensor: None,
        dimmer: None,
    };
}

/// What the sensors of the display measure, which tells the unit so (190-01115-01 Rev. BA,
/// sec. 31.4.22).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sensors {
    /// The temperature of the air, Celsius.
    pub static_c: Option<f64>,
    /// That with the heat of the speed, Celsius.
    pub total_c: Option<f64>,
    /// How fast the aircraft goes through the air, knots.
    pub true_kt: Option<f64>,
    /// The airspeed that is indicated, knots.
    pub indicated_kt: Option<f64>,
    /// The altitude that its altimeter shows, feet.
    pub altitude_ft: Option<f64>,
    /// What that is set to, inches of mercury.
    pub setting_inhg: Option<f64>,
    /// The fuel in all tanks together, US gallons.
    pub fuel_gal: Option<f64>,
    /// What the engine uses in an hour, US gallons.
    pub flow_gph: Option<f64>,
}

impl Sensors {
    /// Nobody tells anything.
    pub const NONE: Self = Self {
        static_c: None,
        total_c: None,
        true_kt: None,
        indicated_kt: None,
        altitude_ft: None,
        setting_inhg: None,
        fuel_gal: None,
        flow_gph: None,
    };
}

/// The heights that clear everything within ten nautical miles, from the grid that is published
/// (sec. 18.1).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SafeHeights {
    /// Of the aircraft.
    pub around: Option<Height>,
    /// Of the course that it is to fly.
    pub route: Option<Height>,
}

impl SafeHeights {
    /// None is known.
    pub const NONE: Self = Self {
        around: None,
        route: None,
    };
}

/// What the unit finds wrong with itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Faults {
    /// The picture is gone.
    pub picture: bool,
    /// The display is so hot that its light is reduced.
    pub hot: bool,
    /// The fan has power and does not turn as it should.
    pub fan: bool,
    /// The output for a main flag of the course indicator was switched off, since it took too
    /// much current.
    pub flag_output: bool,
    /// The module with the configuration cannot be reached.
    pub configuration: bool,
    /// The calibration is lost.
    pub calibration: bool,
    /// What is wrong with the card inside the unit.
    pub inner_card: Option<InnerCardFault>,
    /// The radio for speech.
    pub com: ComFaults,
    /// The receiver for navigation.
    pub nav: ReceiverFaults,
    /// The receiver for the glide slope.
    pub glideslope: ReceiverFaults,
    /// The receiver for satellites.
    pub satellites: ReceiverFaults,
    /// The battery of its clock is low.
    pub clock_battery: bool,
}

impl Faults {
    /// Nothing.
    pub const NONE: Self = Self {
        picture: false,
        hot: false,
        fan: false,
        flag_output: false,
        configuration: false,
        calibration: false,
        inner_card: None,
        com: ComFaults {
            is_silent: false,
            is_hot: false,
            is_low: false,
            needs_service: false,
        },
        nav: ReceiverFaults::NONE,
        glideslope: ReceiverFaults::NONE,
        satellites: ReceiverFaults::NONE,
        clock_battery: false,
    };
}

/// What is wrong with the card inside the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InnerCardFault {
    /// It has an error.
    Error,
    /// It has failed or is gone.
    Missing,
}

/// What is wrong with the radio for speech.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComFaults {
    /// It does not answer the rest of the unit.
    pub is_silent: bool,
    /// It is too hot.
    pub is_hot: bool,
    /// Its supply is too low.
    pub is_low: bool,
    /// It asks for service, and may go on working.
    pub needs_service: bool,
}

/// What is wrong with a receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReceiverFaults {
    /// It does not answer the rest of the unit.
    pub is_silent: bool,
    /// It asks for service, and may go on working.
    pub needs_service: bool,
}

impl ReceiverFaults {
    /// Nothing.
    pub const NONE: Self = Self {
        is_silent: false,
        needs_service: false,
    };
}
