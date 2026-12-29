//! Units that are fitted, and an aircraft that has none of them.

mod probes;
mod steering;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::aircraft::{Aircraft, AudioPanelKind, CoDetector, c172s};
use crate::command::{Command, NavCommand};
use crate::demo::Flier;
use crate::sensed::failures::{CabinFailure, Failure};
use crate::suite::alerts::AlertLevel;
use crate::suite::fms::{PlanCommand, PlanSource};
use crate::suite::nav::{NAVIGATOR_RECEIVER, NavSource};

/// Under way in an aircraft that has been changed by `fit`.
fn under_way(fit: impl FnOnce(&mut Aircraft)) -> Flier {
    let mut aircraft = c172s("N12345");
    fit(&mut aircraft);
    let mut flier = Flier::touring_in(aircraft);
    flier.standby = true;
    flier.fly(1.0);
    flier
}

fn with_detector() -> Flier {
    under_way(|aircraft| aircraft.fitted.co_detector = Some(CoDetector::default()))
}

/// What of `named` the crew is told, with how urgent it is.
fn told(flier: &Flier, named: &str) -> Vec<(String, AlertLevel)> {
    let crew = flier.suite.alerts.crew.iter();
    let about = crew.filter(|alert| alert.text.contains(named));
    about.map(|a| (a.text.clone(), a.level)).collect()
}

/// 190-02472-00 Rev. G, "Changing the Navigation Source"
#[test]
fn the_needle_follows_the_navigator_by_its_plan_or_its_receiver_or_not_at_all() {
    let mut flier = under_way(|_| {});
    let of = |source| Command::Nav(NavCommand::Source(source));
    let internal = Command::Plan(PlanCommand::Source(PlanSource::Internal));
    let steps = [
        (of(NavSource::Gps), Some(NavSource::Gps)),
        (of(NAVIGATOR_RECEIVER), Some(NAVIGATOR_RECEIVER)),
        (of(NavSource::Vloc(1)), None),
        (of(NavSource::Gps), Some(NavSource::Gps)),
        (internal, None),
    ];
    for (command, follows) in steps {
        flier.send(command.clone());
        assert_eq!(flier.suite.navigator_needle(), follows, "{command:?}");
    }
}

#[test]
fn a_leaking_exhaust_and_a_dead_detector_are_told_of() {
    let caution = |text: &str| [(text.into(), AlertLevel::Caution)];
    let mut flier = with_detector();
    assert_eq!(told(&flier, "CO "), []);
    let leak = Failure::Cabin(CabinFailure::Exhaust);
    flier.failures.fail(leak);
    flier.fly(0.1);
    assert!(flier.suite.co_is_high());
    assert_eq!(told(&flier, "CO "), caution("CO LEVEL"));
    // A detector that has died measures no carbon monoxide either.
    flier.failures.fail(Failure::Cabin(CabinFailure::Detector));
    flier.fly(0.1);
    assert_eq!(told(&flier, "CO "), caution("CO FAIL"));
    flier.failures.repair_all();
    flier.fly(0.1);
    assert_eq!(told(&flier, "CO "), []);
}

#[test]
fn the_more_carbon_monoxide_there_is_the_sooner_the_crew_is_told() {
    let minutes = |ppm: f64| {
        let mut suite = with_detector().suite;
        suite.sensed.cabin.as_mut().unwrap().co_ppm = ppm;
        (0..180).find(|_| {
            let high = suite.co_is_high();
            suite.measure_cabin(60.0);
            high
        })
    };
    assert_eq!(minutes(30.0), None);
    let told = [30.1, 50.0, 50.1, 100.0, 100.1, 300.0, 300.1].map(minutes);
    assert_eq!(told, [120, 120, 60, 60, 10, 10, 0].map(Some));
}

#[test]
fn clean_air_ends_the_caution_and_starts_its_time_anew() {
    let mut suite = with_detector().suite;
    let mut breathe = |ppm: f64, minutes: f64| {
        suite.sensed.cabin.as_mut().unwrap().co_ppm = ppm;
        suite.measure_cabin(minutes * 60.0);
        suite.co_is_high()
    };
    assert!(!breathe(150.0, 9.0) && breathe(150.0, 1.0));
    assert!(!breathe(4.0, 1.0));
    assert!(!breathe(150.0, 9.0) && breathe(150.0, 1.0));
}

#[test]
fn a_detector_that_is_silent_for_a_while_forgets_no_time() {
    let mut suite = with_detector().suite;
    suite.sensed.cabin.as_mut().unwrap().co_ppm = 150.0;
    let measured = suite.sensed.cabin;
    suite.measure_cabin(9.0 * 60.0);
    suite.sensed.cabin = None;
    suite.measure_cabin(60.0);
    assert!(!suite.co_is_high());
    suite.sensed.cabin = measured;
    assert!(!suite.co_is_high());
    suite.measure_cabin(60.0);
    assert!(suite.co_is_high());
}

#[test]
fn the_log_has_columns_for_a_detector_that_is_fitted() {
    let columns = |flier: &Flier| {
        let cells = flier.suite.log_row().cells.into_iter();
        let cabin = cells.filter(|c| ["Carbon monoxide", "Cabin altitude"].contains(&&*c.name));
        cabin.map(|cell| cell.value).collect::<Vec<_>>()
    };
    let mut flier = with_detector();
    let altitude = format!("{:.0}", flier.suite.sensed.cabin.unwrap().altitude_ft);
    assert_eq!(columns(&flier), ["4", &altitude]);
    flier.failures.fail(Failure::Cabin(CabinFailure::Detector));
    flier.fly(0.1);
    assert_eq!(columns(&flier), ["", ""], "the columns stay");
    assert!(columns(&under_way(|_| {})).is_empty());
}

#[test]
fn a_silent_controller_of_the_lights_is_told_of() {
    let mut flier = under_way(|aircraft| aircraft.fitted.lights_controller = true);
    assert_eq!(told(&flier, "ECS"), []);
    flier.failures.fail(Failure::LightsController);
    flier.fly(0.1);
    let caution = [("ECS FAIL".into(), AlertLevel::Caution)];
    assert_eq!(told(&flier, "ECS"), caution);
}

#[test]
fn a_landing_gear_that_is_down_is_told_last_and_without_a_sound() {
    let mut flier = under_way(|aircraft| {
        aircraft.fitted.retractable_gear = true;
        aircraft.fitted.lights_controller = true;
    });
    assert_eq!(told(&flier, "GEAR"), []);
    flier.failures.fail(Failure::LightsController);
    flier.fly(0.1);
    let sounds = flier.suite.alerts.sounds.len();
    flier.fault = |sensed| sensed.gear_down = true;
    flier.fly(0.1);
    let safe = [("GEAR DOWN".into(), AlertLevel::Safe)];
    assert_eq!(told(&flier, "GEAR"), safe);
    let last = flier.suite.alerts.crew.last().unwrap();
    assert_eq!(last.text, "GEAR DOWN", "whatever asks for more comes first");
    assert_eq!(flier.suite.alerts.sounds.len(), sounds);
    flier.suite.aircraft.fitted.retractable_gear = false;
    flier.fly(0.1);
    assert_eq!(told(&flier, "GEAR"), [], "a fixed one is always down");
}

#[test]
fn an_aircraft_misses_no_unit_it_does_not_have() {
    let mut flier = under_way(|_| {});
    let healthy = flier.suite.alerts.crew.len();
    let cabin = [CabinFailure::Detector, CabinFailure::Exhaust].map(Failure::Cabin);
    for failure in cabin.into_iter().chain([Failure::LightsController]) {
        flier.failures.fail(failure);
        flier.fly(0.1);
        assert_eq!(flier.suite.alerts.crew.len(), healthy, "{failure:?}");
        assert!(!failure.is_aboard(&flier.suite.aircraft));
    }
    let detector = with_detector().suite.aircraft;
    assert!(cabin.iter().all(|failure| failure.is_aboard(&detector)));
    assert!(!Failure::LightsController.is_aboard(&detector));
}

#[test]
fn an_audio_panel_fails_only_where_there_is_one() {
    let panel = [Failure::AudioPanel, Failure::AudioPanelPower];
    for (kind, fitted) in [
        (AudioPanelKind::None, false),
        (AudioPanelKind::OwnKeys, true),
        (AudioPanelKind::Remote, true),
    ] {
        let mut aircraft = c172s("N12345");
        aircraft.fitted.audio_panel = kind;
        for failure in panel {
            assert_eq!(
                failure.is_aboard(&aircraft),
                fitted,
                "{kind:?}: {failure:?}"
            );
        }
    }
}
