//! What whoever installs the display sets up of it, before the pilot has touched it.

use alloc::vec::Vec;

use crate::aircraft::{Aircraft, AudioPanelKind, BandKind, EngineValue, StripPart, c172s, n642sp};
use crate::command::{Command, Setting};
use crate::demo::{FIELD_FT, Flier};
use crate::sensed::{EngineSensors, Sensed};
use crate::suite::Suite;
use crate::suite::alerts::AlertLevel;
use crate::suite::memory::Memory;
use crate::suite::settings::{DataBarSetup, DataField, FlightField};

/// Parked at the field with the engine off and the altimeter set to the field, in `aircraft`.
fn parked(aircraft: Aircraft) -> Flier {
    let mut flier = Flier::touring_in(aircraft);
    flier.fault = |sensed| {
        sensed.on_ground = true;
        sensed.engine = at_rest(sensed);
        if let Some(air) = &mut sensed.air {
            (air.ias_kt, air.pressure_alt_ft, air.vs_fpm) = (0.0, FIELD_FT, 0.0);
        }
        if let Some(fix) = &mut sensed.gps {
            (fix.at, fix.altitude_ft) = (crate::demo::FIELD, Some(FIELD_FT));
            fix.ground_speed_kt = 0.0;
        }
    };
    // The airports around are looked up every few seconds.
    flier.fly(6.0);
    flier
}

/// What the engine gives before it is started, on the battery.
fn at_rest(sensed: &Sensed) -> EngineSensors {
    EngineSensors {
        rpm: Some(0.0),
        manifold_inhg: Some(29.8),
        fuel_flow_gph: Some(0.0),
        fuel_psi: Some(0.0),
        oil_psi: Some(0.0),
        oil_f: Some(70.0),
        cht_f: [Some(70.0); 4],
        egt_f: [Some(70.0); 4],
        volts: Some(24.1),
        amps: Some(-11.0),
        ..sensed.engine
    }
}

/// The alerts of `flier` with how urgent they are.
fn alerts(flier: &Flier) -> Vec<(&str, AlertLevel)> {
    let crew = flier.suite.alerts.crew.iter();
    crew.map(|alert| (alert.text.as_str(), alert.level))
        .collect()
}

#[test]
fn an_aircraft_names_the_values_that_are_alerted_to_with_the_engine_at_rest() {
    let mut aircraft = c172s("N12345");
    assert_eq!(alerts(&parked(aircraft.clone())), []);
    aircraft.engine.alerted_at_rest = [EngineValue::FuelPressure].into();
    let flier = parked(aircraft);
    assert_eq!(alerts(&flier), [("FUEL PRESS", AlertLevel::Warning)]);
    let flier = parked(n642sp());
    let expected = [
        ("OIL PRESS", AlertLevel::Warning),
        ("AMPS", AlertLevel::Caution),
    ];
    assert_eq!(alerts(&flier), expected);
}

#[test]
fn the_gauges_of_n642sp_mean_what_is_fitted_to_them() {
    use BandKind::{Caution, Normal, Plain, Warning};
    let engine = n642sp().engine;
    let judged = |gauge: Option<&crate::aircraft::Gauge>, values: &[f64]| -> Vec<BandKind> {
        let gauge = gauge.unwrap();
        values.iter().map(|value| gauge.judge(*value)).collect()
    };
    let speeds = judged(
        engine.gauge(EngineValue::Rpm),
        &[900.0, 2_300.0, 2_700.0, 2_710.0, 2_900.0],
    );
    assert_eq!(speeds, [Plain, Normal, Normal, Warning, Warning]);
    let oil = judged(
        engine.gauge(EngineValue::OilTemperature),
        &[70.0, 180.0, 247.0],
    );
    assert_eq!(oil, [Plain, Normal, Warning]);
    let volts = judged(
        engine.gauge(EngineValue::Volts),
        &[19.0, 21.0, 24.1, 28.0, 28.2, 30.0, 33.0],
    );
    let expected = [Warning, Caution, Normal, Normal, Plain, Caution, Caution];
    assert_eq!(volts, expected);
    assert_eq!(engine.gauge(EngineValue::ManifoldPressure), None);
}

#[test]
fn what_the_engine_does_not_measure_is_neither_told_nor_reckoned_with() {
    let mut flier = Flier::touring_in(c172s("N12345"));
    flier.fly(1.0);
    assert!(flier.suite.engine.power.is_some());
    let mut flier = Flier::touring_in(n642sp());
    flier.fly(1.0);
    assert_eq!(flier.suite.sensed.engine.manifold_inhg, None);
    assert_eq!(flier.suite.engine.power, None);
    assert_eq!(alerts(&flier), []);
}

#[test]
fn n642sp_differs_from_its_type_in_its_setup_alone() {
    let (type_, tail) = (c172s("N642SP"), n642sp());
    let flags = |aircraft: &Aircraft| -> Vec<(char, f64)> {
        let flags = aircraft.flags.iter();
        flags.map(|flag| (flag.letter, flag.kt)).collect()
    };
    let four = [('A', 105.0), ('Y', 74.0), ('G', 68.0), ('X', 62.0)];
    assert_eq!(flags(&tail), four);
    assert!(type_.fitted.incidence_probe && !tail.fitted.incidence_probe);
    let panels = (type_.fitted.audio_panel, tail.fitted.audio_panel);
    assert_eq!(panels, (AudioPanelKind::Remote, AudioPanelKind::OwnKeys));
    assert!(tail.strip.is_wide() && !type_.strip.is_wide());
    assert!(
        !tail
            .strip
            .0
            .contains(&StripPart::Bar(EngineValue::FuelPressure))
    );
    assert_eq!(
        (type_.speeds, type_.autopilot),
        (tail.speeds, tail.autopilot)
    );
    assert_eq!((type_.mass, type_.checklists), (tail.mass, tail.checklists));
}

#[test]
fn the_bar_begins_as_it_was_installed_and_stays_as_the_pilot_left_it() {
    let fields = |suite: &Suite| suite.settings.data_bar.fields.clone();
    let installed = n642sp().data_bar;
    assert_ne!(installed, DataBarSetup::default());
    let mut suite = Suite::new(n642sp());
    assert_eq!(suite.settings.data_bar, installed);
    let new = Suite::remembering(n642sp(), Memory::default());
    assert_eq!(
        new.settings.data_bar, installed,
        "a memory with nothing in it"
    );
    let chosen = DataBarSetup {
        fields: [DataField::Flight(FlightField::Load)].into(),
        ..installed
    };
    let set = Command::Set(Setting::DataBar(chosen.clone()));
    suite.command(set, &crate::navdata::EmptyNavDb).unwrap();
    let again = Suite::remembering(n642sp(), suite.memory());
    assert_eq!(fields(&again), chosen.fields);
}

/// 190-01115-01, section 31.4.23: more than 100 feet off the elevation of the field.
#[test]
fn on_the_ground_the_crew_is_reminded_of_an_altimeter_that_is_not_set() {
    const REMINDER: (&str, AlertLevel) = ("SET BARO", AlertLevel::Advisory);
    let mut flier = parked(n642sp());
    let reminded = |flier: &Flier| alerts(flier).contains(&REMINDER);
    assert!(!reminded(&flier), "it is set to the field");
    let field = flier.suite.selections.baro_inhg;
    // An inch of mercury is about a thousand feet.
    for (off_inhg, expected) in [(0.09, false), (0.12, true), (-0.12, true), (0.0, false)] {
        flier.suite.selections.set_baro(field + off_inhg);
        flier.fly(0.1);
        assert_eq!(reminded(&flier), expected, "{off_inhg}");
    }
    flier.suite.selections.set_baro(field + 0.5);
    flier.fly(0.1);
    assert!(reminded(&flier));
    flier.fault = |sensed| sensed.on_ground = false;
    flier.fly(0.1);
    assert!(!reminded(&flier), "in the air");
}

#[test]
fn an_aircraft_without_the_reminder_and_a_height_nobody_knows_are_not_told_of() {
    let unset = |mut flier: Flier| {
        flier.suite.selections.set_baro(31.0);
        flier.fly(0.1);
        alerts(&flier).iter().any(|(text, _)| *text == "SET BARO")
    };
    assert!(unset(parked(n642sp())));
    assert!(!unset(parked(c172s("N12345"))));
    let mut lost = parked(n642sp());
    lost.suite.nearest_airport = None;
    assert!(!unset(lost));
}
