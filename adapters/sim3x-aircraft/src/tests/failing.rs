//! Units that fail in flight and are repaired, as an instructor has them do.

use sim3x_avionics::aircraft::{CoDetector, Fitted};
use sim3x_avionics::sensed::failures::{AttitudeFailure, DataLinkFailure, Failure};
use sim3x_avionics::sensed::units::RadioUnits;
use sim3x_avionics::sensed::{ReceiverState, Sensed, WeatherProduct};

use super::*;

impl Flown {
    fn sensed(&self) -> &Sensed {
        &self.deck.suite.sensed
    }

    /// Everything the crew is told of, alerts and messages.
    fn told_of(&self) -> Vec<String> {
        let alerts = &self.deck.suite.alerts;
        let crew = alerts.crew.iter().map(|alert| alert.text.clone());
        let messages = alerts.messages.iter();
        crew.chain(messages.map(|message| message.text.clone()))
            .collect()
    }
}

/// Every unit an aircraft may have, so that each of them can fail.
fn everything() -> Fitted {
    Fitted {
        co_detector: Some(CoDetector::default()),
        lights_controller: true,
        retractable_gear: true,
        // The servos that can fail are those of the display's own autopilot.
        other_autopilot: false,
    }
}

#[test]
fn every_failure_comes_in_flight_and_leaves_nothing_behind() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.deck.suite.aircraft.fitted = everything();
    flown.fly(5.0);
    let health = |flown: &Flown| {
        let sensed = flown.sensed();
        let status = &flown.deck.suite.status;
        // A radar is answered for one step now and then, whatever has failed.
        let units = RadioUnits {
            replying: false,
            ..sensed.units
        };
        (
            flown.told_of(),
            [sensed.air.is_some(), sensed.attitude.is_some()],
            [sensed.gps.is_some(), sensed.standby.is_some()],
            [status.miscompares.clone(), status.uncompared.clone()],
            (sensed.data_link.state, units),
            (sensed.navigator.link, sensed.navigator.message),
            [
                sensed.servos.available,
                sensed.servos.trim_failed,
                sensed.terrain_failed,
                sensed.databases_expired,
                status.display.is_on(),
            ],
        )
    };
    let probes = |flown: &Flown| {
        format!("{:?}", flown.sensed().engine)
            .matches("None")
            .count()
    };
    let doubts = |flown: &Flown| {
        let sensed = flown.sensed();
        let attitude = sensed.attitude.unwrap();
        let air = sensed.air.unwrap();
        (
            attitude.heading_deg.is_none() || attitude.heading_doubtful,
            air.oat_c.is_none(),
            air.aoa.is_none(),
            [sensed.gps, sensed.navigator.fix]
                .map(|fix| fix.map(|fix| (fix.augmented, fix.integrity_lost))),
        )
    };
    let (well, all_probes, sure) = (health(&flown), probes(&flown), doubts(&flown));
    for listed in Failure::all() {
        // Both are the same to an installation that hears no weather.
        let unseen = listed.failure == Failure::DataLink(DataLinkFailure::NoStation);
        flown.deck.failures.fail(listed.failure);
        flown.fly(0.3);
        let shows = health(&flown) != well
            || probes(&flown) != all_probes
            || doubts(&flown) != sure
            || flown.deck.suite.status.aligning;
        assert!(shows || unseen, "{} shows nothing", listed.name);
        flown.deck.failures.repair(listed.failure);
        // A reference that comes back settles first, and the display starts.
        let dark = !flown.deck.suite.status.display.is_on();
        flown.fly(if dark { 40.0 } else { 11.0 });
        assert_eq!(health(&flown), well, "after {}", listed.name);
        assert_eq!(probes(&flown), all_probes, "after {}", listed.name);
        assert_eq!(doubts(&flown), sure, "after {}", listed.name);
    }
}

#[test]
fn the_display_and_the_navigator_have_an_antenna_each() {
    /// What the display flies by.
    #[derive(Debug, PartialEq)]
    enum By {
        ItsOwn,
        TheNavigators,
        Nothing,
    }
    let positions = |name: &str| {
        let mut flown = Flown::at(FIELD, 70.0);
        flown.fly(5.0);
        assert!(flown.deck.failures.switch(name, true), "{name}");
        flown.fly(0.3);
        let told = flown.told_of();
        let borrowed = told.iter().any(|t| t == "Using external GPS position data");
        let sensed = flown.sensed();
        let display = match sensed.gps {
            Some(_) if borrowed => By::TheNavigators,
            Some(_) => By::ItsOwn,
            None => By::Nothing,
        };
        (display, sensed.navigator.fix.is_some())
    };
    assert_eq!(positions("gps"), (By::Nothing, false));
    assert_eq!(positions("gps-antenna-open"), (By::TheNavigators, true));
    assert_eq!(positions("gps-antenna-shorted"), (By::TheNavigators, true));
    assert_eq!(positions("gps-receiver"), (By::TheNavigators, true));
    assert_eq!(positions("navigator-position"), (By::ItsOwn, false));
    assert_eq!(positions("navigator"), (By::ItsOwn, false));
}

#[test]
fn a_dead_receiver_keeps_the_weather_it_had() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.weather = true;
    flown.fly(20.0);
    let age = |flown: &Flown| {
        let weather = flown.sensed().weather.as_ref().unwrap();
        weather.age_min(WeatherProduct::RegionalRadar).unwrap()
    };
    assert!(flown.sensed().data_link.uplink);
    let before = age(&flown);
    let receiver = Failure::DataLink(DataLinkFailure::Lost);
    flown.deck.failures.fail(receiver);
    flown.fly(60.0);
    let link = &flown.sensed().data_link;
    assert_eq!((link.state, link.uplink), (ReceiverState::Failed, false));
    assert!(flown.sensed().traffic.is_none());
    assert!((age(&flown) - before - 1.0).abs() < 0.01);
    flown.deck.failures.repair(receiver);
    flown.fly(1.0);
    assert!(flown.sensed().data_link.uplink && flown.sensed().traffic.is_some());
}

#[test]
fn a_reference_that_finds_its_level_in_flight_has_no_attitude_meanwhile() {
    let mut flown = Flown::at(FIELD, 70.0);
    let no_standby = Failure::Standby(sim3x_avionics::sensed::failures::StandbyFailure::Lost);
    flown.deck.failures.fail(no_standby);
    let level = Failure::Attitude(AttitudeFailure::Aligning);
    flown.deck.failures.fail(level);
    flown.fly(1.0);
    assert!(flown.sensed().attitude.is_none() && flown.sensed().aligning.is_some());
    flown.deck.failures.repair(level);
    flown.fly(1.0);
    assert!(flown.sensed().attitude.is_some() && flown.sensed().aligning.is_none());
}
