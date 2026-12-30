//! What each failure takes from what the sensors give.

use crate::earth::wrap_360;
use crate::sensed::units::{ComFault, NavFault, TransponderFault};
use crate::sensed::{
    EngineSensors, Fault, FaultKind, GpsFix, Navigator, NavigatorLink, ReceiverState, Satellite,
    Sensed, Unit,
};

use super::{
    AirDataFailure, AttitudeFailure, AutopilotFailure, CabinFailure, DataLinkFailure,
    DisplayFailure, Failure, HeadingFailure, NavigatorFailure, NetworkFailure, Probe,
    SatelliteFailure, Servo, ServoFault, StandbyFailure,
};

/// How far a wrong attitude is off, degrees of pitch and bank.
const ATTITUDE_OFF_DEG: [f64; 2] = [4.0, 9.0];
/// How far a wrong heading is off, degrees.
const HEADING_OFF_DEG: f64 = 18.0;
/// How far wrong air data are off, knots and feet.
const AIR_OFF: [f64; 2] = [16.0, -320.0];
/// What an exhaust that leaks adds to the cabin, parts per million: so much that a detector
/// tells of it at once.
const LEAK_PPM: f64 = 350.0;
/// How far a reference that looks for its level has come.
const HALFWAY: f64 = 0.5;
/// Position error with three satellites, and without corrections, feet.
const THREE_FT: f64 = 160.0;
const UNCORRECTED_FT: f64 = 32.0;

impl Failure {
    /// Takes away what the failed unit does not give, and adds what it reports.
    pub(super) fn apply(self, sensed: &mut Sensed) {
        match self {
            Self::Adahrs => {
                AttitudeFailure::Lost.apply(sensed);
                AirDataFailure::Lost.apply(sensed);
                // The transponder is wired to this unit, which speaks for it.
                sensed.units.transponder = Some(TransponderFault::Silent);
            }
            Self::Attitude(failure) => failure.apply(sensed),
            Self::AirData(failure) => failure.apply(sensed),
            Self::Heading(failure) => failure.apply(sensed),
            Self::Satellites(failure) => failure.apply(sensed),
            Self::Navigator(failure) => failure.apply(sensed),
            Self::Standby(failure) => failure.apply(sensed),
            Self::Transponder(fault) => transponder(sensed, fault),
            Self::TransponderLine => transponder(sensed, TransponderFault::Silent),
            Self::TransponderPower => {
                transponder(sensed, TransponderFault::Silent);
                sensed.units.transponder_mute = true;
                DataLinkFailure::Lost.apply(sensed);
                report(sensed, Unit::Transponder, FaultKind::Silent);
            }
            Self::DataLink(failure) => failure.apply(sensed),
            Self::EngineInterface => {
                sensed.engine = EngineSensors::default();
                report(sensed, Unit::EngineInterface, FaultKind::Hardware);
            }
            Self::Probe(probe) => probe.apply(&mut sensed.engine),
            Self::RollServo => servo(sensed, Unit::RollServo),
            Self::PitchServo => servo(sensed, Unit::PitchServo),
            Self::PitchTrim => sensed.servos.trim_failed = true,
            Self::ServoFault(servo, fault) => report(sensed, servo.unit(), fault.kind()),
            Self::Autopilot(failure) => failure.apply(sensed),
            // What comes through the switch is for all its failures together to say.
            Self::DisconnectSwitch(_) => {}
            Self::Cabin(failure) => failure.apply(sensed),
            Self::LightsController => sensed.lights_controller = false,
            Self::Terrain => {
                sensed.terrain_failed = true;
                report(sensed, Unit::Display, FaultKind::DatabaseError);
            }
            Self::Display(failure) => failure.apply(sensed),
            Self::Network(failure) => failure.apply(sensed),
            Self::Com(number, fault) => {
                com(sensed, number, fault);
                if let Some(unpowered) = radio(&mut sensed.units.com_unpowered, number) {
                    *unpowered |= fault == ComFault::Silent;
                }
            }
            Self::Nav(number, fault) => {
                nav(sensed, number, fault);
                if let Some(unpowered) = radio(&mut sensed.units.nav_unpowered, number) {
                    *unpowered |= fault == NavFault::Silent;
                }
            }
            // The radio works on, and is heard over other wires.
            Self::RadioLine(number) => {
                com(sensed, number, ComFault::Silent);
                nav(sensed, number, NavFault::Silent);
            }
            Self::RadioCourse(number) => {
                report(sensed, Unit::NavCom(number), FaultKind::CourseMismatch);
            }
            Self::AudioPanel => report(sensed, Unit::AudioPanel, FaultKind::Hardware),
            Self::AudioPanelPower => sensed.units.audio_panel_silent = true,
        }
    }
}

/// Has a radio tell of `fault`, unless it is `silent` and tells of nothing.
fn tell<T: PartialEq>(told: &mut Option<T>, silent: T, fault: T) {
    if *told != Some(silent) {
        *told = Some(fault);
    }
}

/// Has a communication radio tell of `fault`.
fn com(sensed: &mut Sensed, number: u8, fault: ComFault) {
    if let Some(com) = radio(&mut sensed.units.com, number) {
        tell(com, ComFault::Silent, fault);
    }
    if fault == ComFault::Silent {
        report(sensed, Unit::NavCom(number), FaultKind::Silent);
    }
}

/// Has a navigation receiver tell of `fault`.
fn nav(sensed: &mut Sensed, number: u8, fault: NavFault) {
    if let Some(nav) = radio(&mut sensed.units.nav, number) {
        tell(nav, NavFault::Silent, fault);
    }
    if fault == NavFault::Silent {
        report(sensed, Unit::NavCom(number), FaultKind::Silent);
    }
}

/// Has the transponder tell of `fault`. Its receivers work on.
fn transponder(sensed: &mut Sensed, fault: TransponderFault) {
    let units = &mut sensed.units;
    tell(&mut units.transponder, TransponderFault::Silent, fault);
    units.replying = false;
    units.transponder_mute |= fault == TransponderFault::Failed;
}

/// What a unit reports, once whatever number of failures make it.
fn report(sensed: &mut Sensed, unit: Unit, kind: FaultKind) {
    let fault = Fault { unit, kind };
    if !sensed.faults.contains(&fault) {
        sensed.faults.push(fault);
    }
}

/// What belongs to a radio counted from one.
fn radio<T>(of_each: &mut [T; 2], number: u8) -> Option<&mut T> {
    of_each.get_mut(usize::from(number).checked_sub(1)?)
}

fn servo(sensed: &mut Sensed, unit: Unit) {
    sensed.servos.available = false;
    report(sensed, unit, FaultKind::Hardware);
}

impl Servo {
    const fn unit(self) -> Unit {
        match self {
            Self::Roll => Unit::RollServo,
            Self::Pitch => Unit::PitchServo,
            Self::Trim => Unit::TrimServo,
        }
    }
}

impl ServoFault {
    const fn kind(self) -> FaultKind {
        match self {
            Self::Temperature => FaultKind::Temperature,
            Self::Supply => FaultKind::PowerSupply,
            Self::Clutch => FaultKind::Clutch,
        }
    }
}

impl AutopilotFailure {
    fn apply(self, sensed: &mut Sensed) {
        match self {
            Self::Power => (sensed.servos.available, sensed.servos.unpowered) = (false, true),
            Self::TrimInput => report(sensed, Unit::TrimServo, FaultKind::TrimInput),
            Self::KeyStuck => report(sensed, Unit::AfcsController, FaultKind::KeyStuck),
            Self::VoicesMissing => {
                report(
                    sensed,
                    Unit::AfcsController,
                    FaultKind::AudioDatabaseMissing,
                );
            }
        }
    }
}

impl CabinFailure {
    fn apply(self, sensed: &mut Sensed) {
        match self {
            Self::Detector => sensed.cabin = None,
            Self::Exhaust => {
                if let Some(cabin) = &mut sensed.cabin {
                    cabin.co_ppm += LEAK_PPM;
                }
            }
        }
    }
}

impl AttitudeFailure {
    fn apply(self, sensed: &mut Sensed) {
        match self {
            Self::Lost => {
                sensed.attitude = None;
                sensed.aligning = None;
                report(sensed, Unit::Adahrs, FaultKind::Hardware);
            }
            Self::Aligning => {
                sensed.attitude = None;
                sensed.aligning = Some(HALFWAY);
            }
            // Without an attitude there is no level to doubt.
            Self::Upset => sensed.aligning = sensed.attitude.map(|_| HALFWAY).or(sensed.aligning),
            Self::Wrong => {
                if let Some(attitude) = &mut sensed.attitude {
                    let [pitch, roll] = ATTITUDE_OFF_DEG;
                    attitude.pitch_deg = (attitude.pitch_deg + pitch).min(90.0);
                    attitude.roll_deg = (attitude.roll_deg + roll).min(180.0);
                }
            }
            Self::NotCalibrated => {
                sensed.attitude = None;
                sensed.aligning = None;
                report(sensed, Unit::Adahrs, FaultKind::NotCalibrated);
            }
        }
    }
}

impl AirDataFailure {
    fn apply(self, sensed: &mut Sensed) {
        match self {
            Self::Lost => {
                sensed.air = None;
                report(sensed, Unit::Adahrs, FaultKind::Hardware);
            }
            Self::Wrong => {
                if let Some(air) = &mut sensed.air {
                    let [kt, ft] = AIR_OFF;
                    air.ias_kt += kt;
                    air.pressure_alt_ft += ft;
                }
            }
            Self::Temperature => {
                if let Some(air) = &mut sensed.air {
                    air.oat_c = None;
                }
            }
            Self::AngleOfAttack => {
                if let Some(air) = &mut sensed.air {
                    air.aoa = None;
                }
            }
        }
    }
}

impl HeadingFailure {
    fn apply(self, sensed: &mut Sensed) {
        let told = match self {
            Self::Lost | Self::Wrong => None,
            Self::Disturbed => Some(FaultKind::MagneticAnomaly),
            Self::NotCalibrated => Some(FaultKind::MagnetometerNotCalibrated),
            Self::FieldModelInvalid => Some(FaultKind::FieldModelInvalid),
            Self::FieldModelOutOfDate => Some(FaultKind::FieldModelOutOfDate),
        };
        if let Some(kind) = told {
            report(sensed, Unit::Adahrs, kind);
        }
        let Some(attitude) = &mut sensed.attitude else {
            return;
        };
        match self {
            Self::Lost | Self::NotCalibrated | Self::FieldModelInvalid => {
                attitude.heading_deg = None;
            }
            Self::Wrong => {
                let off = |heading| wrap_360(heading + HEADING_OFF_DEG);
                attitude.heading_deg = attitude.heading_deg.map(off);
            }
            // The unit itself decides what is left of the heading.
            Self::Disturbed | Self::FieldModelOutOfDate => {}
        }
    }
}

impl SatelliteFailure {
    /// Takes away from `satellites` what no receiver aboard has of them any more. A failure of the
    /// display's own receiver leaves them to the others.
    pub fn befalls<'a>(self, satellites: impl Iterator<Item = &'a mut Satellite>) {
        let lost = |satellite: &mut Satellite| *satellite = satellite.unheard();
        match self {
            Self::Lost => satellites.for_each(lost),
            Self::ThreeLeft => satellites
                .filter(|satellite| satellite.gives_distance())
                .skip(3)
                .for_each(lost),
            Self::Corrections => {
                satellites.for_each(|satellite| *satellite = satellite.without_corrections());
            }
            Self::AntennaOpen | Self::AntennaShorted | Self::Receiver | Self::Integrity => {}
        }
    }

    fn apply(self, sensed: &mut Sensed) {
        self.befalls(sensed.satellites.iter_mut());
        match self {
            Self::Lost => {
                lose_position(sensed);
                lose_navigator_position(sensed);
            }
            Self::AntennaOpen => {
                lose_position(sensed);
                report(sensed, Unit::Display, FaultKind::AntennaOpen);
            }
            Self::AntennaShorted => {
                lose_position(sensed);
                report(sensed, Unit::Display, FaultKind::AntennaShorted);
            }
            Self::Receiver => {
                lose_position(sensed);
                sensed.satellites.clear();
                report(sensed, Unit::Display, FaultKind::ReceiverService);
            }
            Self::ThreeLeft => {
                for fix in fixes(sensed) {
                    (fix.altitude_ft, fix.vertical_fpm) = (None, None);
                    fix.height_accuracy_ft = None;
                    fix.accuracy_ft = fix.accuracy_ft.max(THREE_FT);
                    fix.integrity_lost = true;
                }
            }
            Self::Integrity => {
                for fix in fixes(sensed) {
                    fix.integrity_lost = true;
                }
            }
            Self::Corrections => {
                for fix in fixes(sensed) {
                    let before = fix.accuracy_ft;
                    fix.augmented = false;
                    fix.accuracy_ft = fix.accuracy_ft.max(UNCORRECTED_FT);
                    if fix.accuracy_ft > before {
                        fix.height_accuracy_ft = None;
                    }
                }
            }
        }
    }
}

/// The positions of the display and of the external navigator.
fn fixes(sensed: &mut Sensed) -> impl Iterator<Item = &mut GpsFix> {
    let navigator = sensed.navigator.fix.iter_mut();
    sensed.gps.iter_mut().chain(navigator)
}

/// The satellites tell the time too.
fn lose_position(sensed: &mut Sensed) {
    sensed.gps = None;
    sensed.utc_s = None;
    for satellite in &mut sensed.satellites {
        *satellite = satellite.unheard();
    }
}

/// The transponder has its position from the navigator. Without one its receiver cannot say
/// where the others are either.
fn lose_navigator_position(sensed: &mut Sensed) {
    sensed.navigator.fix = None;
    if sensed.data_link.state == ReceiverState::Operating {
        DataLinkFailure::Unavailable.apply(sensed);
    }
}

impl NavigatorFailure {
    fn apply(self, sensed: &mut Sensed) {
        let navigator = &mut sensed.navigator;
        match self {
            Self::Lost => {
                *navigator = Navigator {
                    link: NavigatorLink::Silent,
                    ..Navigator::default()
                };
                lose_navigator_position(sensed);
            }
            Self::PlanLine if navigator.link == NavigatorLink::Working => {
                navigator.link = NavigatorLink::PlanLost;
            }
            Self::PlanLine => {}
            Self::Setting => navigator.unreadable = navigator.link != NavigatorLink::Silent,
            Self::Position => lose_navigator_position(sensed),
            Self::Message => navigator.message = navigator.link != NavigatorLink::Silent,
        }
    }
}

impl StandbyFailure {
    fn apply(self, sensed: &mut Sensed) {
        match (self, &mut sensed.standby) {
            (Self::Lost, standby) => *standby = None,
            (Self::Attitude, Some(standby)) => standby.attitude = None,
            (Self::AirData, Some(standby)) => standby.air = None,
            (Self::Attitude | Self::AirData, None) => {}
        }
    }
}

impl DataLinkFailure {
    fn apply(self, sensed: &mut Sensed) {
        let link = &mut sensed.data_link;
        match self {
            Self::Lost => link.state = ReceiverState::Failed,
            Self::Standby => link.state = ReceiverState::Standby,
            Self::Unavailable => link.state = ReceiverState::Unavailable,
            Self::NoStation => {}
        }
        link.uplink = false;
        link.stations.clear();
        if self != Self::NoStation {
            sensed.traffic = None;
        }
    }
}

impl Probe {
    fn apply(self, engine: &mut EngineSensors) {
        let cylinder = |number: u8| usize::from(number).checked_sub(1);
        let reading = match self {
            Self::Rpm => Some(&mut engine.rpm),
            Self::Manifold => Some(&mut engine.manifold_inhg),
            Self::FuelFlow => Some(&mut engine.fuel_flow_gph),
            Self::FuelPressure => Some(&mut engine.fuel_psi),
            Self::OilPressure => Some(&mut engine.oil_psi),
            Self::OilTemperature => Some(&mut engine.oil_f),
            Self::CylinderHead(number) => cylinder(number).and_then(|n| engine.cht_f.get_mut(n)),
            Self::Exhaust(number) => cylinder(number).and_then(|n| engine.egt_f.get_mut(n)),
            Self::FuelLeft => Some(&mut engine.fuel_left_gal),
            Self::FuelRight => Some(&mut engine.fuel_right_gal),
            Self::Volts => Some(&mut engine.volts),
            Self::Amps => Some(&mut engine.amps),
            Self::Flaps => Some(&mut engine.flaps_deg),
            Self::Trim => Some(&mut engine.pitch_trim),
        };
        if let Some(reading) = reading {
            *reading = None;
        }
    }
}

impl DisplayFailure {
    fn apply(self, sensed: &mut Sensed) {
        let kind = match self {
            Self::Cooling => FaultKind::Temperature,
            Self::Supply => FaultKind::PowerSupply,
            Self::ConfigurationError => FaultKind::ConfigurationError,
            Self::ConfigurationMissing => FaultKind::ConfigurationMissing,
            Self::SoundsMissing => FaultKind::AudioDatabaseMissing,
            Self::SoundsIncompatible => FaultKind::AudioDatabaseIncompatible,
            Self::DatabasesExpired => {
                sensed.databases_expired = true;
                return;
            }
            // There is nothing to tell it with.
            Self::Power => {
                sensed.display_unpowered = true;
                return;
            }
        };
        report(sensed, Unit::Display, kind);
    }
}

impl NetworkFailure {
    fn apply(self, sensed: &mut Sensed) {
        let kind = match self {
            Self::Conflict => FaultKind::NetworkConflict,
            Self::Address => FaultKind::NetworkAddress,
            Self::Backup => FaultKind::BackupInterface,
        };
        report(sensed, Unit::Adahrs, kind);
    }
}
