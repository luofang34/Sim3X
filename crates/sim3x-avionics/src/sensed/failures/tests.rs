//! Every failure, on a flight with everything aboard working but the one unit.

mod reference;
mod satellites;
mod servos;
mod silent;

use alloc::borrow::ToOwned;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::aircraft::{AudioPanelKind, CoDetector, Fitted, c172s};
use crate::command::{Command, RadioCommand, TunerId};
use crate::demo::{Flier, LOCALIZER_KHZ, VOR_KHZ};
use crate::sensed::{CYLINDERS, EngineSensors, NavGuidance, NavigatorLink, Satellite};
use crate::suite::afcs::AfcsKey;

/// What is there to be seen of the aircraft's health.
fn seen(flier: &Flier) -> BTreeSet<String> {
    let suite = &flier.suite;
    let sensed = &suite.sensed;
    let status = &suite.status;
    let crew = suite.alerts.crew.iter().map(|alert| alert.text.clone());
    let messages = suite.alerts.messages.iter();
    let messages = messages.map(|message| format!("'{}'", message.text));
    let differ = status.miscompares.iter();
    let differ = differ.map(|what| format!("{what} MISCOMP"));
    let alone = status.uncompared.iter();
    let alone = alone.map(|what| format!("{what} NO COMP"));
    let services = [
        suite.receiver.state.text().to_owned(),
        format!("navigator {:?}", sensed.navigator.link),
        format!("receiver {:?}", sensed.data_link.state),
        format!("traffic {:?}", sensed.traffic_service()),
    ];
    let mut all: BTreeSet<_> = crew.chain(messages).chain(differ).chain(alone).collect();
    all.extend(services);
    all.extend(missing(flier).into_iter().map(str::to_owned));
    all.extend(silent_probes(&sensed.engine));
    all.extend(radio_faults(sensed).map(str::to_owned));
    all
}

/// What the units no longer give, or give with a doubt.
fn missing(flier: &Flier) -> Vec<&'static str> {
    let suite = &flier.suite;
    let sensed = &suite.sensed;
    let (attitude, air, gps) = (sensed.attitude, sensed.air, sensed.gps);
    let [first, second] = &sensed.nav;
    let no_glideslope = first.as_ref().is_some_and(|signal| {
        !matches!(
            signal.guidance,
            NavGuidance::Localizer {
                up_deg: Some(_),
                ..
            }
        )
    });
    let states = [
        ("no attitude", attitude.is_none()),
        ("aligning", suite.status.aligning),
        ("dark display", !suite.status.display.is_on()),
        (
            "no heading",
            attitude.is_some_and(|a| a.heading_deg.is_none()),
        ),
        (
            "doubtful heading",
            attitude.is_some_and(|a| a.heading_doubtful),
        ),
        ("no air data", air.is_none()),
        ("no air temperature", air.is_some_and(|a| a.oat_c.is_none())),
        ("no angle of attack", air.is_some_and(|a| a.aoa.is_none())),
        ("no position", gps.is_none()),
        (
            "position without altitude",
            gps.is_some_and(|fix| fix.altitude_ft.is_none()),
        ),
        ("integrity lost", gps.is_some_and(|fix| fix.integrity_lost)),
        ("navigator without position", sensed.navigator.fix.is_none()),
        (
            "navigator without altitude",
            sensed
                .navigator
                .fix
                .is_some_and(|fix| fix.altitude_ft.is_none()),
        ),
        (
            "navigator without integrity",
            sensed.navigator.fix.is_some_and(|fix| fix.integrity_lost),
        ),
        (
            "navigator without corrections",
            sensed.navigator.fix.is_some_and(|fix| !fix.augmented),
        ),
        ("no plan guidance", suite.fms.guidance.is_none()),
        ("message at the navigator", sensed.navigator.message),
        ("NO ADSB", !suite.radios.transponder.can_broadcast(sensed)),
        (
            "no answer to radar",
            suite.radios.transponder.reply(sensed).is_none(),
        ),
        ("no traffic", sensed.traffic.is_none()),
        ("no NAV 1", first.is_none()),
        ("no glideslope", no_glideslope),
        ("no NAV 2", second.is_none()),
        ("no autopilot", !sensed.servos.available),
        ("no trim", sensed.servos.trim_failed),
        ("disconnect held", sensed.servos.disconnect_held),
        ("nothing watches the ground", sensed.terrain_failed),
        ("old databases", sensed.databases_expired),
        ("no audio panel", !sensed.audio_panel_works()),
        ("no engine", sensed.engine == EngineSensors::default()),
    ];
    let states = states.into_iter().filter(|(_, is)| *is);
    states.map(|(state, _)| state).collect()
}

/// The single probes that read nothing while the engine interface works.
fn silent_probes(engine: &EngineSensors) -> Vec<String> {
    if *engine == EngineSensors::default() {
        return Vec::new();
    }
    let probes = [
        ("rpm", engine.rpm),
        ("manifold", engine.manifold_inhg),
        ("fuel flow", engine.fuel_flow_gph),
        ("fuel pressure", engine.fuel_psi),
        ("oil pressure", engine.oil_psi),
        ("oil temperature", engine.oil_f),
        ("left tank", engine.fuel_left_gal),
        ("right tank", engine.fuel_right_gal),
        ("volts", engine.volts),
        ("amps", engine.amps),
        ("flaps", engine.flaps_deg),
        ("trim position", engine.pitch_trim),
    ];
    let probes = probes.map(|(probe, reading)| (probe.to_owned(), reading));
    let cylinders = |what: &'static str, readings: [Option<f64>; CYLINDERS]| {
        let numbered = (1..).zip(readings);
        numbered.map(move |(number, reading)| (format!("{what} {number}"), reading))
    };
    let probes = probes.into_iter().chain(cylinders("head", engine.cht_f));
    let probes = probes.chain(cylinders("exhaust", engine.egt_f));
    let silent = probes.filter(|(_, reading)| reading.is_none());
    silent.map(|(probe, _)| format!("no {probe}")).collect()
}

/// What the radios say of themselves.
fn radio_faults(sensed: &Sensed) -> impl Iterator<Item = &'static str> {
    let units = &sensed.units;
    let com = units.com.iter().flatten().map(|fault| fault.message());
    let nav = units.nav.iter().flatten().map(|fault| fault.message());
    let transponder = units.transponder.map(TransponderFault::message);
    com.chain(nav).chain(transponder)
}

/// An aircraft that has every unit there is.
fn complete() -> Aircraft {
    let mut aircraft = c172s("N12345");
    aircraft.fitted = Fitted {
        co_detector: Some(CoDetector::default()),
        lights_controller: true,
        incidence_probe: true,
        audio_panel: AudioPanelKind::Remote,
        ..Fitted::default()
    };
    aircraft
}

/// On the way to the airport with everything aboard, both receivers tuned.
fn healthy() -> Flier {
    let mut flier = Flier::touring_in(complete());
    flier.standby = true;
    for (n, khz) in [(0, LOCALIZER_KHZ), (1, VOR_KHZ)] {
        flier.send(Command::Radio(RadioCommand::Active(TunerId::Nav(n), khz)));
    }
    // The airspaces ahead are looked at every few seconds.
    flier.fly(6.0);
    flier
}

/// What each failure shows that was not there, in the words of the guide where it has any.
#[rustfmt::skip]
const SHOWS: [(&str, &[&str]); 119] = [
    ("adahrs", &["'ADAHRS1 hardware fault'", "ADC FAIL", "ADC REVERT", "AHRS FAIL", "AHRS REVERT", "ALT NO COMP", "ATT NO COMP", "HDG NO COMP", "IAS NO COMP", "XPDR"]),
    ("attitude", &["'ADAHRS1 hardware fault'", "AHRS FAIL", "AHRS REVERT", "ATT NO COMP", "HDG NO COMP"]),
    ("attitude-aligning", &["AHRS REVERT", "ATT NO COMP", "HDG NO COMP", "aligning"]),
    ("attitude-upset", &["aligning"]),
    ("attitude-wrong", &["ATT MISCOMP"]),
    ("attitude-not-calibrated", &["'AHRS not calibrated'", "AHRS FAIL", "AHRS REVERT", "ATT NO COMP", "HDG NO COMP"]),
    ("air-data", &["'ADAHRS1 hardware fault'", "'AHRS not receiving air data'", "ADC FAIL", "ADC REVERT", "ALT NO COMP", "IAS NO COMP"]),
    ("air-data-wrong", &["ALT MISCOMP", "IAS MISCOMP"]),
    ("outside-air-probe", &["no air temperature"]),
    ("angle-of-attack", &["AOA FAIL", "no angle of attack"]),
    ("magnetometer", &["'AHRS not receiving magnetometer data'", "HDG NO COMP", "no heading"]),
    ("magnetometer-disturbed", &["'AHRS magnetic anomaly - check mag installation'", "doubtful heading"]),
    ("magnetometer-wrong", &["HDG MISCOMP"]),
    ("magnetometer-not-calibrated", &["'AHRS magnetometer not calibrated'", "'AHRS not receiving magnetometer data'", "HDG NO COMP", "no heading"]),
    ("field-model", &["'AHRS magnetic field model invalid'", "'AHRS not receiving magnetometer data'", "HDG NO COMP", "no heading"]),
    ("field-model-old", &["'AHRS IGRF data out of date'"]),
    ("gps", &["'AHRS not receiving GPS data'", "'Lost Satellite Reception'", "Lost Satellite Reception", "NO ADSB", "navigator without position", "no plan guidance", "no position", "no traffic", "receiver Unavailable", "traffic None"]),
    ("gps-three-satellites", &["2D Differential", "integrity lost", "navigator without altitude", "navigator without integrity", "position without altitude"]),
    ("gps-integrity", &["integrity lost", "navigator without integrity"]),
    ("gps-corrections", &["3D GPS Location", "navigator without corrections"]),
    ("gps-antenna-open", &["'Lost Satellite Reception'", "'PFD1 GPS antenna not connected'", "'Using external GPS position data'", "Lost Satellite Reception"]),
    ("gps-antenna-shorted", &["'Lost Satellite Reception'", "'PFD1 GPS antenna shorted to ground'", "'Using external GPS position data'", "Lost Satellite Reception"]),
    ("gps-receiver", &["'Lost Satellite Reception'", "'PFD1 GPS receiver needs service'", "'Using external GPS position data'", "Lost Satellite Reception"]),
    ("navigator", &["'Not receiving data on ARINC 429 channel 1'", "'Not receiving external GPS 1 RS-232 Aviation data'", "'Using internal GPS flight plan for navigation'", "NO ADSB", "navigator Silent", "navigator without position", "no traffic", "receiver Unavailable", "traffic None"]),
    ("navigator-link", &["'Not receiving external GPS 1 RS-232 Aviation data'", "'Using internal GPS flight plan for navigation'", "navigator PlanLost"]),
    ("navigator-setting", &["'ARINC 429 receiver error'", "'Using internal GPS flight plan for navigation'"]),
    ("navigator-position", &["'Using internal GPS flight plan for navigation'", "NO ADSB", "navigator without position", "no traffic", "receiver Unavailable", "traffic None"]),
    ("navigator-message", &["message at the navigator"]),
    ("standby", &["ALT NO COMP", "ATT NO COMP", "HDG NO COMP", "IAS NO COMP"]),
    ("standby-attitude", &["ATT NO COMP", "HDG NO COMP"]),
    ("standby-air-data", &["ALT NO COMP", "IAS NO COMP"]),
    ("transponder", &["XPDR FAULT", "no answer to radar"]),
    ("transponder-configuration", &["XPDR CONFIG ERROR"]),
    ("transponder-power", &["'Not receiving XPDR TIS-A RS-232 data'", "XPDR", "no answer to radar", "no traffic", "receiver Failed", "traffic None"]),
    ("transponder-link", &["XPDR"]),
    ("traffic-receiver", &["no traffic", "receiver Failed", "traffic None"]),
    ("traffic-standby", &["no traffic", "receiver Standby", "traffic None"]),
    ("traffic-unavailable", &["no traffic", "receiver Unavailable", "traffic None"]),
    ("ground-stations", &["traffic AirToAir"]),
    ("engine-box", &["'EIS hardware fault'", "EIS FAIL", "FUEL QTY L", "FUEL QTY R", "no engine"]),
    ("probe-rpm", &["no rpm"]),
    ("probe-manifold", &["no manifold"]),
    ("probe-fuel-flow", &["no fuel flow"]),
    ("probe-fuel-pressure", &["no fuel pressure"]),
    ("probe-oil-pressure", &["no oil pressure"]),
    ("probe-oil-temperature", &["no oil temperature"]),
    ("probe-cht1", &["no head 1"]),
    ("probe-cht2", &["no head 2"]),
    ("probe-cht3", &["no head 3"]),
    ("probe-cht4", &["no head 4"]),
    ("probe-egt1", &["no exhaust 1"]),
    ("probe-egt2", &["no exhaust 2"]),
    ("probe-egt3", &["no exhaust 3"]),
    ("probe-egt4", &["no exhaust 4"]),
    ("probe-fuel-left", &["FUEL QTY L", "no left tank"]),
    ("probe-fuel-right", &["FUEL QTY R", "no right tank"]),
    ("probe-volts", &["no volts"]),
    ("probe-amps", &["no amps"]),
    ("probe-flaps", &["no flaps"]),
    ("probe-trim", &["no trim position"]),
    ("roll-servo", &["'Roll servo hardware fault'", "no autopilot"]),
    ("pitch-servo", &["'Pitch servo hardware fault'", "no autopilot"]),
    ("pitch-trim", &["no trim"]),
    ("roll-servo-hot", &["'Roll servo temperature out of spec'"]),
    ("roll-servo-supply", &["'Roll servo power supply fault'"]),
    ("roll-servo-clutch", &["'Servo Clutch Fault'"]),
    ("pitch-servo-hot", &["'Pitch servo temperature out of spec'"]),
    ("pitch-servo-supply", &["'Pitch servo power supply fault'"]),
    ("pitch-servo-clutch", &["'Servo Clutch Fault'"]),
    ("trim-servo-hot", &["'Trim servo temperature out of spec'"]),
    ("trim-servo-supply", &["'Trim servo power supply fault'"]),
    ("trim-servo-clutch", &["'Servo Clutch Fault'"]),
    ("trim-input", &["'Servo Trim Input Fault'"]),
    ("autopilot-power", &["no autopilot"]),
    ("autopilot-key", &["'AFCS Controller Key Stuck'"]),
    ("autopilot-voices", &["'AFCS Controller Audio Database Missing'"]),
    ("disconnect-shorted", &["disconnect held"]),
    ("disconnect-dead", &[]),
    ("co-detector", &["CO FAIL"]),
    ("exhaust-leak", &["CO LEVEL"]),
    ("lights-controller", &["ECS FAIL"]),
    ("terrain", &["'Database Error'", "nothing watches the ground"]),
    ("display-cooling", &["'PFD1 temperature out of spec'"]),
    ("display-supply", &["'PFD1 power supply fault'"]),
    ("display-power", &["dark display"]),
    ("configuration-error", &["'Config module error'"]),
    ("configuration-missing", &["'Config module missing'"]),
    ("sounds-missing", &["'PFD1 audio database missing'"]),
    ("sounds-incompatible", &["'PFD1 audio database incompatible'"]),
    ("databases-expired", &["old databases"]),
    ("network-conflict", &["'Network communication error'"]),
    ("network-address", &["'ADAHRS1 Network address changed'"]),
    ("network-backup", &["'ADAHRS1 using backup RS-232 interface'"]),
    ("com1-pilot-key", &["PILOT PTT STUCK"]),
    ("com1-copilot-key", &["COPILOT PTT STUCK"]),
    ("com1-both-keys", &["BOTH PTT STUCK"]),
    ("com1-transmitter", &["TX HARDWARE FAULT"]),
    ("com1-hot", &["TEMP TOO HIGH"]),
    ("com1-supply", &["SUPPLY VOLTAGE LOW"]),
    ("com1-power", &["'Not receiving nav/comm 1 RS-232 data'", "COM"]),
    ("com2-transmitter", &["TX HARDWARE FAULT"]),
    ("com2-hot", &["TEMP TOO HIGH"]),
    ("com2-supply", &["SUPPLY VOLTAGE LOW"]),
    ("com2-power", &["'Not receiving nav/comm 2 RS-232 data'", "COM"]),
    ("nav1", &["VLOC FAIL", "no NAV 1"]),
    ("nav1-service", &["VLOC NEEDS SERVICE"]),
    ("nav1-glideslope", &["GS FAIL", "no glideslope"]),
    ("nav1-glideslope-service", &["GS NEEDS SERVICE"]),
    ("nav1-transfer-key", &["RMT TRANSFER STUCK"]),
    ("nav1-power", &["'Not receiving nav/comm 1 RS-232 data'", "NAV", "no NAV 1"]),
    ("nav2", &["VLOC FAIL", "no NAV 2"]),
    ("nav2-glideslope", &["GS FAIL"]),
    ("nav2-power", &["'Not receiving nav/comm 2 RS-232 data'", "NAV", "no NAV 2"]),
    ("radio1-link", &["'Not receiving nav/comm 1 RS-232 data'", "COM", "NAV", "no NAV 1"]),
    ("radio2-link", &["'Not receiving nav/comm 2 RS-232 data'", "COM", "NAV", "no NAV 2"]),
    ("radio1-course", &["'VHF nav/comm communication error'"]),
    ("radio2-course", &["'VHF nav/comm communication error'"]),
    ("audio-panel", &["'Audio panel hardware fault'", "no audio panel"]),
    ("audio-panel-power", &["no audio panel"]),
];

#[test]
fn every_failure_shows_what_it_takes_away_and_goes_without_a_trace() {
    let listed = Failure::all().iter().map(|listed| listed.name);
    assert!(
        listed.eq(SHOWS.iter().map(|(name, _)| *name)),
        "every one once"
    );
    let mut unlike = Vec::new();
    for (name, shows) in SHOWS {
        let failure = Failure::named(name).unwrap();
        let mut flier = healthy();
        let before = seen(&flier);
        flier.failures.fail(failure);
        flier.fly(3.0);
        let failed = seen(&flier);
        let new: BTreeSet<&str> = failed.difference(&before).map(String::as_str).collect();
        if new != shows.iter().copied().collect() {
            unlike.push(format!("{name}: {new:?}"));
        }
        flier.failures.repair(failure);
        // The display takes its time to start.
        flier.fly(if name == "display-power" { 40.0 } else { 6.0 });
        assert_eq!(seen(&flier), before, "{name} is repaired");
    }
    assert!(unlike.is_empty(), "{}", unlike.join("\n"));
}

/// Whether the autopilot is still engaged after `failure`, with a standby aboard or without.
fn flies_on(failure: Failure, standby: bool) -> bool {
    let mut flier = healthy();
    if !standby {
        flier.failures.fail(Failure::Standby(StandbyFailure::Lost));
    }
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.fly(1.0);
    assert!(flier.suite.afcs.is_engaged());
    flier.failures.fail(failure);
    flier.fly(3.0);
    flier.suite.afcs.is_engaged()
}

#[test]
fn the_autopilot_lets_go_of_what_it_cannot_fly() {
    let attitude = Failure::Attitude(AttitudeFailure::Lost);
    for (failure, with_standby, alone) in [
        (attitude, true, false),
        (Failure::Adahrs, true, false),
        (Failure::Attitude(AttitudeFailure::Aligning), true, false),
        (Failure::RollServo, false, false),
        (Failure::PitchServo, false, false),
        (Failure::PitchTrim, true, true),
        (Failure::Satellites(SatelliteFailure::Lost), true, true),
        (Failure::Heading(HeadingFailure::Lost), true, true),
        (Failure::EngineInterface, true, true),
    ] {
        assert_eq!(flies_on(failure, true), with_standby, "{failure:?}");
        assert_eq!(
            flies_on(failure, false),
            alone,
            "{failure:?} without a standby"
        );
    }
}

#[test]
fn a_failure_waits_for_its_moment() {
    let mut flier = healthy();
    let gps = Failure::Satellites(SatelliteFailure::Lost);
    flier.failures.fail_at(gps, flier.uptime_s + 10.0);
    flier.fly(9.0);
    assert!(flier.failures.is_on(gps));
    assert_eq!(flier.failures.failed(flier.uptime_s).count(), 0);
    assert!(flier.suite.sensed.gps.is_some());
    flier.fly(1.1);
    assert_eq!(flier.failures.failed(flier.uptime_s).next(), Some(gps));
    assert!(flier.suite.sensed.gps.is_none());
    flier.failures.fail(Failure::Terrain);
    flier.failures.repair_all();
    flier.fly(0.1);
    assert!(flier.suite.sensed.gps.is_some() && !flier.suite.sensed.terrain_failed);
}

#[test]
fn a_failure_is_switched_on_once() {
    let mut failures = Failures::default();
    failures.fail(Failure::Terrain);
    failures.fail_at(Failure::Terrain, 50.0);
    assert_eq!(failures.failed(49.0).count(), 0, "the last word counts");
    assert_eq!(failures.failed(50.0).count(), 1);
    failures.repair(Failure::Terrain);
    assert!(!failures.is_on(Failure::Terrain));
}

/// The time of the avionics begins anew with their power, and the moments that were set do not.
#[test]
fn a_failure_keeps_its_moment_when_the_avionics_start_again() {
    let mut failures = Failures::default();
    failures.fail_at(Failure::Terrain, 50.0);
    failures.fail_at(Failure::PitchTrim, 130.0);
    failures.start_again(100.0);
    let failed = |uptime_s| failures.failed(uptime_s).collect::<Vec<_>>();
    assert_eq!(failed(0.0), [Failure::Terrain], "it had failed");
    assert_eq!(failed(29.0), [Failure::Terrain]);
    assert_eq!(failed(30.0), [Failure::Terrain, Failure::PitchTrim]);
}

#[test]
fn an_instructor_switches_by_name_and_sees_what_is_on() {
    let mut failures = Failures::default();
    let aircraft = complete();
    assert!(failures.switches(&aircraft).all(|(_, on)| !on));
    assert_eq!(failures.switches(&aircraft).count(), Failure::all().len());
    let plain = c172s("N12345");
    let fewer = failures.switches(&plain).map(|(listed, _)| listed.name);
    let fewer: Vec<&str> = fewer.collect();
    assert!(!fewer.contains(&"co-detector") && fewer.contains(&"terrain"));
    assert!(failures.switch("gps", true) && failures.switch("terrain", true));
    let on = |failures: &Failures| -> Vec<&str> {
        let on = failures.switches(&aircraft).filter(|(_, on)| *on);
        on.map(|(listed, _)| listed.name).collect()
    };
    assert_eq!(on(&failures), ["gps", "terrain"]);
    assert!(failures.switch("gps", false));
    assert!(!failures.switch("no-such-thing", true));
    assert_eq!(on(&failures), ["terrain"]);
}

#[test]
fn a_dead_navigator_has_neither_a_plan_nor_a_message() {
    let [lost, line, setting, message] = [
        NavigatorFailure::Lost,
        NavigatorFailure::PlanLine,
        NavigatorFailure::Setting,
        NavigatorFailure::Message,
    ]
    .map(Failure::Navigator);
    for order in [
        [lost, line, setting, message],
        [message, setting, line, lost],
    ] {
        let mut failures = Failures::default();
        for failure in order {
            failures.fail(failure);
        }
        let mut sensed = Sensed::default();
        failures.apply(&mut sensed);
        assert_eq!(sensed.navigator.link, NavigatorLink::Silent);
        assert!(!sensed.navigator.message && !sensed.navigator.unreadable);
    }
}

#[test]
fn a_failure_is_called_by_its_name() {
    for listed in Failure::all() {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        assert!(listed.name.chars().all(plain), "{}", listed.name);
        assert!(!listed.title.is_empty() && !listed.loses.is_empty());
        assert_eq!(Failure::named(listed.name), Some(listed.failure));
        assert_eq!(listed.failure.name(), listed.name);
    }
    let planned = |written: &str| written.parse::<PlannedFailure>();
    let gps = Failure::Satellites(SatelliteFailure::Lost);
    let at = |after_s| {
        Ok(PlannedFailure {
            failure: gps,
            after_s,
        })
    };
    assert_eq!(planned("gps"), at(0.0));
    assert_eq!(planned("gps@90"), at(90.0));
    assert_eq!(planned("gps@1.5"), at(1.5));
    assert_eq!(
        planned("wing"),
        Err(UnreadFailure::Unknown("wing".to_owned()))
    );
    for seconds in ["", "-1", "soon", "inf", "nan"] {
        let written = format!("gps@{seconds}");
        let refused = Err(UnreadFailure::Seconds(seconds.to_owned()));
        assert_eq!(planned(&written), refused);
    }
}
