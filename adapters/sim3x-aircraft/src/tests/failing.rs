//! Units that fail in flight and are repaired, as an instructor has them do.

use sim3x_avionics::aircraft::{AudioPanelKind, CoDetector, Fitted};
use sim3x_avionics::sensed::failures::{
    AttitudeFailure, DataLinkFailure, DisconnectFailure, Failure,
};
use sim3x_avionics::sensed::units::{RadioUnits, TransponderFault};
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
        incidence_probe: true,
        audio_panel: AudioPanelKind::Remote,
        baro_reminder: true,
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
                sensed.servos.disconnect_held,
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
        // The first shows only where weather is heard, the other only under a hand.
        let unseen = [
            Failure::DataLink(DataLinkFailure::NoStation),
            Failure::DisconnectSwitch(DisconnectFailure::Dead),
        ]
        .contains(&listed.failure);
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

/// The weather comes on, past a sending part that has failed and past the line to the display.
#[test]
fn only_the_power_of_the_transponder_takes_the_new_weather() {
    /// Longer than the ground stations take to send the picture once more.
    const LASTS_S: f64 = 200.0;
    for (name, received) in [
        ("transponder-power", false),
        ("transponder", true),
        ("transponder-link", true),
    ] {
        let mut flown = Flown::at(FIELD, 70.0);
        flown.weather = true;
        flown.fly(20.0);
        let age = |flown: &Flown| {
            let weather = flown.sensed().weather.as_ref().unwrap();
            weather.age_min(WeatherProduct::RegionalRadar).unwrap()
        };
        let before = age(&flown);
        assert!(flown.deck.failures.switch(name, true), "{name}");
        flown.fly(LASTS_S);
        let older = age(&flown) - before;
        let same_picture = (older - LASTS_S / 60.0).abs() < 0.01;
        assert_eq!(same_picture, !received, "{name}: {older}");
        assert_eq!(flown.sensed().data_link.uplink, received, "{name}");
    }
}

/// The line of the transponder runs through the air data and attitude unit.
#[test]
fn the_transponder_is_not_heard_past_a_unit_that_gives_nothing() {
    let mut flown = Flown::at(FIELD, 70.0);
    let told = |flown: &Flown| flown.sensed().units.transponder;
    for (reference_silent, air_silent, silent) in [
        (true, false, None),
        (false, true, None),
        (true, true, Some(TransponderFault::Silent)),
        (false, false, None),
    ] {
        flown.fell_silent = flown.now();
        flown.broken.reference_silent = reference_silent;
        flown.broken.air_silent = air_silent;
        flown.fly(10.0);
        assert_eq!(told(&flown), silent, "{reference_silent} {air_silent}");
    }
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
