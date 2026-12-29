//! What can fail aboard, and what the avionics are then no longer given.
//!
//! A host keeps the failures that are switched on beside its sensors, and takes away from
//! what they give what the failed unit would have given. The avionics are never told: they
//! have to find out by themselves, as with real units.

mod effects;
mod list;
mod plan;
mod switch;
#[cfg(test)]
mod tests;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use super::Sensed;
use super::units::{ComFault, NavFault, TransponderFault};
use crate::aircraft::Aircraft;
use crate::suite::alerts::AlertLevel;

pub use plan::{PlannedFailure, UnreadFailure};
pub use switch::DisconnectFailure;

/// Something aboard that can fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Failure {
    /// The air data, attitude and heading unit, all of it.
    Adahrs,
    /// Its attitude.
    Attitude(AttitudeFailure),
    /// Its air data and the probes that belong to them.
    AirData(AirDataFailure),
    /// The magnetometer.
    Heading(HeadingFailure),
    /// The display's satellite receiver.
    Satellites(SatelliteFailure),
    /// The external navigator.
    Navigator(NavigatorFailure),
    /// The standby instrument.
    Standby(StandbyFailure),
    /// The transponder, as far as it tells of it: its sending part, or its configuration.
    Transponder(TransponderFault),
    /// The line over which the air data and attitude unit speaks for the transponder. The
    /// traffic and the weather come on another.
    TransponderLine,
    /// The data link receiver, which hears the traffic and the weather.
    DataLink(DataLinkFailure),
    /// The interface of the engine's probes.
    EngineInterface,
    /// One probe of the engine or the airframe.
    Probe(Probe),
    /// The roll servo of the autopilot.
    RollServo,
    /// The pitch servo of the autopilot.
    PitchServo,
    /// The motor of the pitch trim.
    PitchTrim,
    /// A servo of the autopilot works on, and reports what is wrong with it.
    ServoFault(Servo, ServoFault),
    /// The supply of the autopilot, its controller, and what its trim system is given.
    Autopilot(AutopilotFailure),
    /// The switch on the yoke that disconnects the autopilot.
    DisconnectSwitch(DisconnectFailure),
    /// What is measured of the air in the cabin.
    Cabin(CabinFailure),
    /// The unit that makes the landing and the taxi lights flash.
    LightsController,
    /// The function that watches the ground ahead.
    Terrain,
    /// The display itself.
    Display(DisplayFailure),
    /// The network between the units.
    Network(NetworkFailure),
    /// A communication radio, counted from one.
    Com(u8, ComFault),
    /// A navigation receiver, counted from one.
    Nav(u8, NavFault),
    /// The line from a radio, counted from one, to the display.
    RadioLine(u8),
    /// A radio, counted from one, answers with another course than it was given.
    RadioCourse(u8),
    /// The audio panel.
    AudioPanel,
    /// The supply of the audio panel.
    AudioPanelPower,
    /// The supply of the transponder, and all of the unit with it.
    TransponderPower,
}

/// How the attitude fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttitudeFailure {
    /// There is none.
    Lost,
    /// There is none until the reference has found its level again.
    Aligning,
    /// The reference looks for its level, with an attitude that is still usable.
    Upset,
    /// It is wrong.
    Wrong,
    /// The reference was never calibrated.
    NotCalibrated,
}

/// How the air data fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AirDataFailure {
    /// There are none.
    Lost,
    /// Airspeed and altitude are wrong.
    Wrong,
    /// The temperature probe gives nothing.
    Temperature,
    /// The probe for the angle of attack gives nothing.
    AngleOfAttack,
}

/// How the heading fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadingFailure {
    /// Nothing comes from the magnetometer.
    Lost,
    /// Iron or a current is near the magnetometer: only an aircraft that stands still has a
    /// heading, the one it stood on.
    Disturbed,
    /// It is wrong, and nothing says so.
    Wrong,
    /// The magnetometer was never calibrated.
    NotCalibrated,
    /// The model of the Earth's field cannot be used.
    FieldModelInvalid,
    /// The model of the Earth's field is too old.
    FieldModelOutOfDate,
}

/// How satellite navigation fails. The external navigator has an antenna and a receiver of
/// its own: it loses with the display what no receiver hears, and keeps the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SatelliteFailure {
    /// No signal comes through.
    Lost,
    /// Three satellites are left: enough for a place, not for an altitude.
    ThreeLeft,
    /// Nobody vouches for the position.
    Integrity,
    /// There are no corrections.
    Corrections,
    /// The antenna of the display is not connected.
    AntennaOpen,
    /// The antenna of the display is short-circuited.
    AntennaShorted,
    /// The receiver of the display does not answer.
    Receiver,
}

/// How the external navigator fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavigatorFailure {
    /// Nothing comes from it.
    Lost,
    /// Its flight plan does not come.
    PlanLine,
    /// Its guidance comes in a form the display is not set up for.
    Setting,
    /// Its own receiver has no position.
    Position,
    /// It has a message for its crew.
    Message,
}

/// How the standby instrument fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandbyFailure {
    /// It is dead.
    Lost,
    /// It has no attitude and no heading.
    Attitude,
    /// It has no air data.
    AirData,
}

/// How the data link receiver fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataLinkFailure {
    /// It is dead.
    Lost,
    /// It has gone to standby.
    Standby,
    /// It works and can give nothing.
    Unavailable,
    /// No ground station is heard.
    NoStation,
}

/// A probe of the engine or the airframe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Probe {
    /// Crankshaft speed.
    Rpm,
    /// Manifold pressure.
    Manifold,
    /// Fuel flow.
    FuelFlow,
    /// Fuel pressure.
    FuelPressure,
    /// Oil pressure.
    OilPressure,
    /// Oil temperature.
    OilTemperature,
    /// The head of a cylinder, counted from one.
    CylinderHead(u8),
    /// The exhaust of a cylinder, counted from one.
    Exhaust(u8),
    /// Fuel in the left tank.
    FuelLeft,
    /// Fuel in the right tank.
    FuelRight,
    /// Bus voltage.
    Volts,
    /// What flows into the battery.
    Amps,
    /// Flap position.
    Flaps,
    /// Position of the elevator trim.
    Trim,
}

/// A servo of the autopilot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Servo {
    /// For the roll.
    Roll,
    /// For the pitch.
    Pitch,
    /// For the pitch trim.
    Trim,
}

/// What a servo reports of itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServoFault {
    /// It is too hot or too cold.
    Temperature,
    /// Its supply is out of limits.
    Supply,
    /// Its clutch is stuck.
    Clutch,
}

/// What fails of the autopilot beside its servos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutopilotFailure {
    /// It has no power: its breaker is out.
    Power,
    /// What the trim system is given makes no sense.
    TrimInput,
    /// A key of its controller is stuck.
    KeyStuck,
    /// The controller has no voices.
    VoicesMissing,
}

/// What is wrong in the cabin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CabinFailure {
    /// The detector of carbon monoxide is dead.
    Detector,
    /// The exhaust leaks into the cabin.
    Exhaust,
}

/// How the display itself fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayFailure {
    /// Nothing cools it.
    Cooling,
    /// It has no power. When that is back it starts again.
    Power,
    /// Its supply or its backup battery is out of limits.
    Supply,
    /// Its configuration module cannot be read.
    ConfigurationError,
    /// Its configuration module is not connected.
    ConfigurationMissing,
    /// It has no sounds.
    SoundsMissing,
    /// Its sounds are of another version.
    SoundsIncompatible,
    /// Its databases were not renewed.
    DatabasesExpired,
}

/// How the network between the units fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkFailure {
    /// Two units have one address.
    Conflict,
    /// The address of a unit is not certain.
    Address,
    /// The attitude reference is heard over its second line only.
    Backup,
}

/// What an instructor reads of a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    /// The failure.
    pub failure: Failure,
    /// Its name in commands: small letters, digits and hyphens.
    pub name: &'static str,
    /// What fails.
    pub title: &'static str,
    /// How urgent what the crew is told of it is.
    pub level: AlertLevel,
    /// What it takes away.
    pub loses: &'static str,
}

impl Failure {
    /// Every failure there is, those of one unit together.
    #[must_use]
    pub const fn all() -> &'static [Listed] {
        &list::ALL
    }

    /// The failure called `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let mut listed = Self::all().iter();
        listed
            .find(|listed| listed.name == name)
            .map(|listed| listed.failure)
    }

    /// The list as the help of a program prints it: a line for each, with its name, what
    /// fails and what that takes away.
    #[must_use]
    pub fn manual() -> String {
        let lines = Self::all().iter().map(|listed| {
            let Listed {
                name, title, loses, ..
            } = listed;
            format!("  {name:28}{title}; takes away {loses}\n")
        });
        lines.collect()
    }

    /// Whether it can happen in `aircraft`: a unit that is not fitted cannot fail.
    #[must_use]
    pub const fn is_aboard(self, aircraft: &Aircraft) -> bool {
        match self {
            Self::Cabin(_) => aircraft.fitted.co_detector.is_some(),
            Self::LightsController => aircraft.fitted.lights_controller,
            Self::AudioPanel | Self::AudioPanelPower => aircraft.fitted.audio_panel.is_fitted(),
            Self::AirData(AirDataFailure::AngleOfAttack) => aircraft.fitted.incidence_probe,
            Self::Navigator(_) => aircraft.navigators.external,
            Self::RollServo
            | Self::PitchServo
            | Self::PitchTrim
            | Self::ServoFault(..)
            | Self::Autopilot(_)
            | Self::DisconnectSwitch(_) => aircraft.has_own_autopilot(),
            Self::Com(number, _) => number <= aircraft.com_radios,
            Self::Nav(number, _) | Self::RadioCourse(number) => number <= aircraft.nav_receivers,
            Self::Probe(Probe::CylinderHead(number)) => number <= aircraft.engine.probes.heads(),
            Self::Probe(Probe::Exhaust(number)) => number <= aircraft.engine.probes.exhausts(),
            // One box may hold a radio and a receiver.
            Self::RadioLine(number) => {
                number <= aircraft.com_radios || number <= aircraft.nav_receivers
            }
            _ => true,
        }
    }

    /// Its name in commands.
    #[must_use]
    pub fn name(self) -> &'static str {
        let mut listed = Self::all().iter();
        listed
            .find(|listed| listed.failure == self)
            .map_or("", |listed| listed.name)
    }

    /// Whether no new weather comes from the ground stations.
    #[must_use]
    pub const fn stops_weather(self) -> bool {
        matches!(
            self,
            Self::TransponderPower
                | Self::DataLink(
                    DataLinkFailure::Lost | DataLinkFailure::Standby | DataLinkFailure::NoStation
                )
        )
    }
}

/// The failures that are switched on, each from its own moment on.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Failures {
    /// With the uptime each begins at, seconds; none for one that is there already.
    on: Vec<(Failure, Option<f64>)>,
}

impl Failures {
    /// Fails `failure` now.
    pub fn fail(&mut self, failure: Failure) {
        self.set(failure, None);
    }

    /// Fails `failure` once the avionics have been on for `uptime_s` seconds.
    pub fn fail_at(&mut self, failure: Failure, uptime_s: f64) {
        self.set(failure, Some(uptime_s));
    }

    fn set(&mut self, failure: Failure, from_s: Option<f64>) {
        self.repair(failure);
        self.on.push((failure, from_s));
    }

    /// Repairs `failure`, whether it has begun or not.
    pub fn repair(&mut self, failure: Failure) {
        self.on.retain(|(on, _)| *on != failure);
    }

    /// Fails the failure called `name` now, or repairs it. False where nothing is called so.
    pub fn switch(&mut self, name: &str, on: bool) -> bool {
        let Some(failure) = Failure::named(name) else {
            return false;
        };
        if on {
            self.fail(failure);
        } else {
            self.repair(failure);
        }
        true
    }

    /// Every failure there can be in `aircraft`, each with whether it is switched on: the
    /// list an instructor chooses from.
    pub fn switches<'a>(
        &'a self,
        aircraft: &'a Aircraft,
    ) -> impl Iterator<Item = (&'static Listed, bool)> + 'a {
        let listed = Failure::all().iter();
        let listed = listed.filter(|listed| listed.failure.is_aboard(aircraft));
        listed.map(|listed| (listed, self.is_on(listed.failure)))
    }

    /// Repairs everything.
    pub fn repair_all(&mut self) {
        self.on.clear();
    }

    /// What has failed once the avionics have been on for `uptime_s` seconds.
    pub fn failed(&self, uptime_s: f64) -> impl Iterator<Item = Failure> + '_ {
        let begun = move |from_s: Option<f64>| from_s.is_none_or(|from_s| from_s <= uptime_s);
        let on = self.on.iter().filter(move |(_, from_s)| begun(*from_s));
        on.map(|(failure, _)| *failure)
    }

    /// Goes by the time of avionics that start again after `uptime_s` seconds. What has failed
    /// by then stays so, and what is still to fail does so at the moment it was to.
    pub fn start_again(&mut self, uptime_s: f64) {
        for (_, from_s) in &mut self.on {
            *from_s = from_s
                .map(|from_s| from_s - uptime_s)
                .filter(|from_s| *from_s > 0.0);
        }
    }

    /// Whether `failure` is switched on, now or for later.
    #[must_use]
    pub fn is_on(&self, failure: Failure) -> bool {
        self.on.iter().any(|(on, _)| *on == failure)
    }

    /// Takes away from what the sensors gave what the failed units do not give, and adds
    /// what the units report of themselves.
    pub fn apply(&self, sensed: &mut Sensed) {
        for failure in self.failed(sensed.uptime_s) {
            failure.apply(sensed);
        }
        let held = &mut sensed.servos.disconnect_held;
        *held = self.disconnects(*held, sensed.uptime_s);
    }
}
