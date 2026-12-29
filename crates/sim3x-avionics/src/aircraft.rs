//! The aircraft the display is configured for: its speeds, its engine limits, what its
//! autopilot may do, how it is loaded, and its checklists.

use alloc::string::String;
use alloc::vec::Vec;

mod c172s;
mod fitted;
mod load_dial;
mod n642sp;
mod probes;
mod speed;
mod startup;
mod strip;
mod total_time;

pub use c172s::{c172s, c172s_with_glide};
pub use fitted::{AudioPanelKind, CoDetector, Fitted, RecorderKind};
pub use load_dial::LoadDial;
pub use n642sp::n642sp;
pub use probes::{EngineProbes, ExhaustProbes, TooManyCylinders};
pub use speed::SpeedUnit;
pub use startup::StartupExtent;
pub use strip::{EngineStrip, EngineValue, StripPart};
pub use total_time::TotalTime;

use serde::{Deserialize, Serialize};

use crate::checklists::Checklists;
use crate::command::TunerId;
use crate::sensed::EngineSensors;
use crate::suite::settings::DataBarSetup;

/// Whether the external navigator guides an aircraft whose engine has stopped to an airport,
/// and how the crew asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GlideControl {
    /// It does not.
    #[default]
    None,
    /// It does, asked by a key of the display or of its own.
    Keys,
    /// It does, asked by a key of the display or by a switch on the panel, which takes the
    /// place of its own key.
    Switch,
}

impl GlideControl {
    /// Whether the navigator can do it.
    #[must_use]
    pub const fn is_fitted(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// What makes an airport a poor one for an aircraft whose engine has stopped, as whoever
/// installs the display sets it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct GlideLimits {
    /// A longest runway shorter than this, feet.
    pub least_runway_ft: Option<f64>,
    /// Gusts stronger than this, knots.
    pub greatest_gust_kt: Option<f64>,
    /// Whether only a paved runway will do.
    pub paved_only: bool,
}

/// What a receiver flies of the published departures, arrivals and approaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OwnProcedures {
    /// None: they are the external navigator's.
    #[default]
    None,
    /// Only the last straight part of an approach: for a display with no external navigator
    /// beside it.
    FinalCourse,
    /// All of them.
    All,
}

/// The satellite navigators of a flight deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Navigators {
    /// There is an external navigator beside the display's own receiver.
    pub external: bool,
    /// What the display's own receiver flies of the published procedures.
    pub own_procedures: OwnProcedures,
    /// Whether the external one guides a glide without the engine.
    pub emergency_glide: GlideControl,
}

impl Aircraft {
    /// Whether it has the radio `id`.
    #[must_use]
    pub const fn has_radio(&self, id: TunerId) -> bool {
        match id {
            TunerId::Com(n) => n < self.com_radios,
            TunerId::Nav(n) => n < self.nav_receivers,
        }
    }

    /// Whether the display itself flies the aircraft, by servos of its own.
    #[must_use]
    pub const fn has_own_autopilot(&self) -> bool {
        !self.fitted.other_autopilot
    }
}

/// The airspeeds painted on the tape, knots.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeedMarks {
    /// Stall with full flaps: the white range starts.
    pub stall_flaps_kt: f64,
    /// Stall clean: the green range starts.
    pub stall_clean_kt: f64,
    /// Full flaps may be out below this: the white range ends.
    pub full_flaps_kt: f64,
    /// The first notch of flaps may be out below this.
    pub first_flaps_kt: f64,
    /// Greatest speed in rough air: the green range ends and the yellow starts.
    pub rough_air_kt: f64,
    /// Never exceed.
    pub never_exceed_kt: f64,
    /// Nor this true airspeed, where the installation knows one.
    pub never_exceed_tas_kt: Option<f64>,
    /// Nor this Mach number, where the installation knows one.
    pub never_exceed_mach: Option<f64>,
}

/// A reference speed flagged beside the tape.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeedFlag {
    /// The letter on the flag.
    pub letter: char,
    /// The speed, knots.
    pub kt: f64,
}

/// A band of a gauge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BandKind {
    /// Normal operation.
    Normal,
    /// Allowed with care.
    Caution,
    /// Outside the limits.
    Warning,
    /// Neither good nor bad.
    Plain,
}

/// A range of a gauge's scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScaleBand {
    /// Where it starts.
    pub from: f64,
    /// Where it ends.
    pub to: f64,
    /// What it means.
    pub kind: BandKind,
}

/// A gauge: its scale and its ranges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gauge {
    /// The low end of the scale.
    pub low: f64,
    /// The high end of the scale.
    pub high: f64,
    /// The ranges, in order. A value in none of them is unmarked.
    pub bands: Vec<ScaleBand>,
}

impl Gauge {
    /// What a reading of `value` means.
    #[must_use]
    pub fn judge(&self, value: f64) -> BandKind {
        self.bands
            .iter()
            .find(|band| (band.from..=band.to).contains(&value))
            .map_or_else(|| self.beyond(value), |band| band.kind)
    }

    /// A reading off the end of the scale means what the end means.
    fn beyond(&self, value: f64) -> BandKind {
        let end = if value > self.high {
            self.bands.last().filter(|band| band.to >= self.high)
        } else if value < self.low {
            self.bands.first().filter(|band| band.from <= self.low)
        } else {
            None
        };
        end.map_or(BandKind::Plain, |band| band.kind)
    }

    /// Where `value` lies on the scale, zero to one.
    #[must_use]
    pub fn fraction(&self, value: f64) -> f64 {
        ((value - self.low) / (self.high - self.low)).clamp(0.0, 1.0)
    }
}

/// The engine's gauges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineLimits {
    /// Rated power, horsepower.
    pub rated_hp: f64,
    /// Speed rated power is made at, revolutions per minute.
    pub rated_rpm: f64,
    /// Manifold pressure, where it is measured.
    pub manifold: Option<Gauge>,
    /// Speed.
    pub rpm: Gauge,
    /// Fuel flow.
    pub fuel_flow: Gauge,
    /// Oil pressure.
    pub oil_pressure: Gauge,
    /// Oil temperature.
    pub oil_temperature: Gauge,
    /// Cylinder head temperature.
    pub cht: Gauge,
    /// Temperature of the exhaust, wherever it is measured.
    pub egt: Gauge,
    /// The probes of the two temperatures.
    pub probes: EngineProbes,
    /// Fuel pressure.
    pub fuel_pressure: Gauge,
    /// Quantity in each tank.
    pub fuel: Gauge,
    /// Bus voltage.
    pub volts: Gauge,
    /// What flows into the battery.
    pub amps: Gauge,
    /// The values the crew is alerted to with the engine at rest too, among those that are out
    /// of their limits then in every aircraft: the pressures, the flow, the volts and the
    /// amperes.
    pub alerted_at_rest: Vec<EngineValue>,
}

impl EngineLimits {
    /// The gauge of `value`, where the engine has one.
    #[must_use]
    pub const fn gauge(&self, value: EngineValue) -> Option<&Gauge> {
        Some(match value {
            EngineValue::ManifoldPressure => return self.manifold.as_ref(),
            EngineValue::Rpm => &self.rpm,
            EngineValue::FuelFlow => &self.fuel_flow,
            EngineValue::FuelPressure => &self.fuel_pressure,
            EngineValue::OilPressure => &self.oil_pressure,
            EngineValue::OilTemperature => &self.oil_temperature,
            EngineValue::HeadTemperature => &self.cht,
            EngineValue::ExhaustTemperature => &self.egt,
            EngineValue::Volts => &self.volts,
            EngineValue::Amps => &self.amps,
        })
    }

    /// Leaves of `engine` only what this one measures.
    pub(crate) fn keep_fitted(&self, engine: &mut EngineSensors) {
        self.probes.keep_fitted(engine);
        if self.manifold.is_none() {
            engine.manifold_inhg = None;
        }
    }
}

/// What one installation of the autopilot has and another one lacks. Its keys and modes
/// follow from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutopilotFit {
    /// A yaw damper.
    pub yaw_damper: bool,
    /// A key that levels the aircraft.
    pub level_key: bool,
    /// A mode that holds the track.
    pub track_mode: bool,
    /// A mode for the takeoff, which the go-around button gives on the ground.
    pub takeoff_mode: bool,
    /// The autopilot stays engaged as a go-around begins.
    pub flies_go_around: bool,
}

/// What the autopilot may do.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutopilotLimits {
    /// Slowest and fastest airspeed it flies at, knots.
    pub speed_kt: [f64; 2],
    /// Come to the slowest speed it flies on faster than the first of these, and come to the
    /// fastest on slower than the second, knots.
    pub recovered_speed_kt: [f64; 2],
    /// Least and greatest pitch it commands, degrees.
    pub pitch_deg: [f64; 2],
    /// Greatest bank it commands, degrees.
    pub bank_deg: f64,
    /// Pitch and bank, either way, in which the servos take the controls. Beyond them the
    /// autopilot can neither be engaged nor stay so, and protection does not push, degrees.
    pub attitude_deg: [f64; 2],
    /// Pitch of the takeoff and go-around modes, degrees.
    pub takeoff_pitch_deg: f64,
    /// Speed of the best rate of climb, knots.
    pub climb_kt: f64,
    /// What it has been installed with.
    pub fit: AutopilotFit,
    /// Bank protection starts pushing at the first and lets go at the second, degrees.
    pub protected_bank_deg: [f64; 2],
    /// Pitch protection keeps between these, degrees.
    pub protected_pitch_deg: [f64; 2],
    /// Speed protection keeps between these, knots.
    pub protected_speed_kt: [f64; 2],
}

/// What a loading station holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StationKind {
    /// People.
    Seats,
    /// Baggage.
    Baggage,
    /// Usable fuel.
    Fuel,
}

/// A place the aircraft is loaded at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Station {
    /// Its name.
    pub name: String,
    /// What it holds.
    pub kind: StationKind,
    /// Its arm aft of the datum, inches.
    pub arm_in: f64,
    /// The most it holds, pounds.
    pub max_lb: f64,
}

/// How the aircraft is loaded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MassLayout {
    /// Basic empty weight, pounds.
    pub empty_lb: f64,
    /// Arm of the empty aircraft, inches.
    pub empty_arm_in: f64,
    /// Its stations.
    pub stations: Vec<Station>,
    /// Greatest weight on the ramp, pounds.
    pub max_ramp_lb: f64,
    /// Greatest weight at takeoff, pounds.
    pub max_takeoff_lb: f64,
    /// Greatest weight at landing, pounds.
    pub max_landing_lb: f64,
    /// What it may be loaded for, the widest first; each lies within the one before it.
    pub categories: Vec<Category>,
}

/// A category of flying, with the weights and the centres of gravity it allows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    /// Its name.
    pub name: String,
    /// Outline of its envelope: arm in inches, weight in pounds.
    pub envelope: Vec<[f64; 2]>,
}

/// The aircraft the display is configured for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Aircraft {
    /// Registration.
    pub registration: String,
    /// Type.
    pub type_name: String,
    /// The unit of the airspeeds on the tape.
    pub speed_unit: SpeedUnit,
    /// The airspeeds painted on it.
    pub speeds: SpeedMarks,
    /// The reference speeds flagged beside it.
    pub flags: Vec<SpeedFlag>,
    /// The dial of its accelerometer; without one the display never shows it.
    pub load_dial: Option<LoadDial>,
    /// Speed of the best glide, knots.
    pub glide_kt: f64,
    /// Distance flown for each foot lost at that speed, feet.
    pub glide_ratio: f64,
    /// Where it would rather not glide to.
    pub glide_limits: GlideLimits,
    /// The engine's gauges.
    pub engine: EngineLimits,
    /// Which of them stand beside the flight instruments.
    pub strip: EngineStrip,
    /// How much of the screen the page has that power comes on with.
    pub startup: StartupExtent,
    /// The bar along the top, until the pilot sets it up.
    pub data_bar: DataBarSetup,
    /// While what holds its total time runs.
    pub total_time: TotalTime,
    /// Usable fuel with full tanks, gallons.
    pub fuel_capacity_gal: f64,
    /// Usable fuel filled to the tabs, gallons.
    pub fuel_tabs_gal: f64,
    /// Weight of a gallon of fuel, pounds.
    pub fuel_lb_per_gal: f64,
    /// Height above the ground below which that height is not shown, feet.
    pub least_height_ft: f64,
    /// Communication radios fitted, one or two.
    pub com_radios: u8,
    /// Navigation receivers fitted.
    pub nav_receivers: u8,
    /// Satellite navigators fitted.
    pub navigators: Navigators,
    /// The units it has beyond those every aircraft has.
    pub fitted: Fitted,
    /// What its autopilot may do.
    pub autopilot: AutopilotLimits,
    /// How it is loaded.
    pub mass: MassLayout,
    /// Its checklists, which a new memory card is given a file of.
    pub checklists: Checklists,
}
