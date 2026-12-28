//! What the units report of themselves, in the words of the guide.

use super::*;

/// A fault of each kind, and the words the guide has for it.
const FAULTS: [(Unit, FaultKind, &str); 24] = [
    (
        Unit::Magnetometer,
        FaultKind::Hardware,
        "MAG1 hardware fault",
    ),
    (
        Unit::Display,
        FaultKind::ConfigurationError,
        "Config module error",
    ),
    (
        Unit::Display,
        FaultKind::ConfigurationMissing,
        "Config module missing",
    ),
    (
        Unit::RollServo,
        FaultKind::BackupInterface,
        "Roll servo using backup RS-232 interface",
    ),
    (
        Unit::PitchServo,
        FaultKind::Temperature,
        "Pitch servo temperature out of spec",
    ),
    (
        Unit::AudioPanel,
        FaultKind::PowerSupply,
        "Audio panel power supply fault",
    ),
    (
        Unit::Adahrs,
        FaultKind::NetworkConflict,
        "Network communication error",
    ),
    (
        Unit::Adahrs,
        FaultKind::NetworkAddress,
        "ADAHRS1 Network address changed",
    ),
    (
        Unit::Adahrs,
        FaultKind::NotCalibrated,
        "AHRS not calibrated",
    ),
    (
        Unit::Adahrs,
        FaultKind::MagnetometerNotCalibrated,
        "AHRS magnetometer not calibrated",
    ),
    (
        Unit::Adahrs,
        FaultKind::MagneticAnomaly,
        "AHRS magnetic anomaly - check mag installation",
    ),
    (
        Unit::Adahrs,
        FaultKind::FieldModelInvalid,
        "AHRS magnetic field model invalid",
    ),
    (
        Unit::Adahrs,
        FaultKind::FieldModelOutOfDate,
        "AHRS IGRF data out of date",
    ),
    (
        Unit::Display,
        FaultKind::AudioDatabaseMissing,
        "PFD1 audio database missing",
    ),
    (
        Unit::Display,
        FaultKind::AudioDatabaseIncompatible,
        "PFD1 audio database incompatible",
    ),
    (Unit::Display, FaultKind::DatabaseError, "Database Error"),
    (
        Unit::Display,
        FaultKind::AntennaOpen,
        "PFD1 GPS antenna not connected",
    ),
    (
        Unit::Display,
        FaultKind::AntennaShorted,
        "PFD1 GPS antenna shorted to ground",
    ),
    (
        Unit::Display,
        FaultKind::ReceiverService,
        "PFD1 GPS receiver needs service",
    ),
    (
        Unit::Transponder,
        FaultKind::Silent,
        "Not receiving XPDR TIS-A RS-232 data",
    ),
    (
        Unit::NavCom(1),
        FaultKind::Silent,
        "Not receiving nav/comm 1 RS-232 data",
    ),
    (
        Unit::NavCom(2),
        FaultKind::CourseMismatch,
        "VHF nav/comm communication error",
    ),
    (
        Unit::AfcsController,
        FaultKind::KeyStuck,
        "AFCS Controller Key Stuck",
    ),
    (
        Unit::AfcsController,
        FaultKind::AudioDatabaseMissing,
        "AFCS Controller Audio Database Missing",
    ),
];

#[test]
fn every_fault_is_told_in_the_words_of_the_guide_while_it_lasts() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let quiet = |flier: &Flier| FAULTS.iter().all(|(.., text)| !held(flier, text));
    flier.fly(0.1);
    assert!(quiet(&flier));
    flier.fault = |sensed| {
        let faults = FAULTS.map(|(unit, kind, _)| Fault { unit, kind });
        sensed.faults = faults.to_vec();
    };
    flier.fly(0.1);
    for (unit, kind, text) in FAULTS {
        assert_eq!(Fault { unit, kind }.text(), text);
        assert!(held(&flier, text), "{text}");
    }
    flier.fault = |_| {};
    flier.fly(0.1);
    assert!(quiet(&flier));
}
