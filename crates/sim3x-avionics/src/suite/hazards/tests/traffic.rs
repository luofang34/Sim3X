use alloc::borrow::ToOwned;
use alloc::vec;
use alloc::vec::Vec;

use super::super::Threat;
use super::heard;
use crate::command::{AlertCommand, Command, Select, Setting};
use crate::demo::Flier;
use crate::sensed::{ReceiverState, Sensed, Traffic};
use crate::suite::alerts::Sound;
use crate::suite::settings::{AltitudeMode, HazardSetup, TrafficSetup};
use avionics_traffic::Protection;

/// Another aircraft `nm` away on the true `bearing`, `above_ft` the pressure altitude flown,
/// going the opposite way.
fn other(sensed: &Sensed, ident: &str, [bearing, nm, above_ft]: [f64; 3]) -> Traffic {
    let fix = sensed.gps.unwrap();
    Traffic {
        ident: ident.to_owned(),
        at: fix.at.moved(bearing, nm),
        altitude_ft: Some(sensed.air.unwrap().pressure_alt_ft + above_ft),
        track_deg: Some(fix.track_deg + 180.0),
        ground_speed_kt: 100.0,
        ..Traffic::default()
    }
}

fn threats(flier: &Flier) -> Vec<(&str, Threat)> {
    let tracks = flier.suite.hazards.traffic.iter();
    tracks
        .map(|t| (t.traffic.ident.as_str(), t.threat))
        .collect()
}

fn set_up(flier: &mut Flier, traffic: TrafficSetup) {
    flier.send(Command::Set(Setting::Hazards(HazardSetup {
        traffic,
        ..HazardSetup::default()
    })));
}

#[test]
fn heights_are_compared_as_pressure_altitudes_whatever_the_altimeter_is_set_to() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| sensed.traffic = Some(vec![other(sensed, "N1", [0.0, 4.0, 700.0])]);
    for inhg in [29.92, 30.42, 29.12] {
        flier.send(Command::Select(Select::Baro(inhg)));
        flier.fly(0.2);
        let above = flier.suite.hazards.traffic[0].above_ft.unwrap();
        assert!((above - 700.0).abs() < 1.0, "{above} at {inhg}");
    }
    let shown = flier.suite.flight.altitude_ft.unwrap();
    assert!((shown - flier.altitude_ft).abs() > 500.0, "{shown}");
}

#[test]
fn six_miles_and_twelve_hundred_feet_are_near() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| {
        sensed.traffic = Some(vec![
            other(sensed, "IN", [0.0, 5.9, 1_150.0]),
            other(sensed, "FAR", [0.0, 6.1, 1_150.0]),
            other(sensed, "HIGH", [0.0, 5.9, 1_250.0]),
        ]);
    };
    flier.fly(0.1);
    let expected = [
        ("IN", Threat::Near),
        ("HIGH", Threat::Other),
        ("FAR", Threat::Other),
    ];
    assert_eq!(threats(&flier), expected);
}

/// One head on that is `edge_nm` away in `seconds`.
fn coming(sensed: &mut Sensed, seconds: f64, edge_nm: f64) {
    let fix = sensed.gps.unwrap();
    let nm = edge_nm + (fix.ground_speed_kt + 100.0) * seconds / 3_600.0;
    sensed.traffic = Some(vec![other(sensed, "N1", [fix.track_deg, nm, 0.0])]);
}

#[test]
fn a_higher_aircraft_is_warned_earlier_and_a_slow_one_as_early_as_a_fast_one() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut told = |altitude_ft, tas_kt, fault| {
        (flier.altitude_ft, flier.tas_kt, flier.fault) = (altitude_ft, tas_kt, fault);
        flier.fly(0.1);
        threats(&flier)[0].1
    };
    for tas_kt in [70.0, 105.0, 160.0] {
        let low = |sensed: &mut Sensed| coming(sensed, 29.0, 0.35);
        assert_eq!(told(3_000.0, tas_kt, low), Threat::Alert, "{tas_kt}");
        let low = |sensed: &mut Sensed| coming(sensed, 31.0, 0.35);
        assert_eq!(told(3_000.0, tas_kt, low), Threat::Near, "{tas_kt}");
        assert_eq!(told(7_000.0, tas_kt, low), Threat::Alert, "{tas_kt}");
        let middle = |sensed: &mut Sensed| coming(sensed, 41.0, 0.55);
        assert_eq!(told(7_000.0, tas_kt, middle), Threat::Near, "{tas_kt}");
        assert_eq!(told(12_000.0, tas_kt, middle), Threat::Alert, "{tas_kt}");
    }
}

#[test]
fn the_airspace_protected_goes_by_the_table_to_its_edges() {
    let rows = [
        (-1_000.0, [30.0, 850.0, 0.35]),
        (4_999.0, [30.0, 850.0, 0.35]),
        (5_000.0, [40.0, 850.0, 0.55]),
        (9_999.0, [40.0, 850.0, 0.55]),
        (10_000.0, [45.0, 850.0, 0.80]),
        (19_999.0, [45.0, 850.0, 0.80]),
        (20_000.0, [48.0, 850.0, 1.10]),
        // The last row is for altitudes above this one.
        (42_000.0, [48.0, 850.0, 1.10]),
        (42_001.0, [48.0, 1_200.0, 1.10]),
    ];
    for (altitude_ft, [seconds, height_ft, within_nm]) in rows {
        let expected = Protection {
            seconds,
            height_ft,
            within_nm,
        };
        let found = Protection::around(altitude_ft);
        assert_eq!(found, expected, "at {altitude_ft} ft");
    }
}

#[test]
fn one_that_climbs_into_the_way_is_an_alert_and_one_without_a_height_is_none() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| {
        let fix = sensed.gps.unwrap();
        let near = |sensed: &Sensed, ident| Traffic {
            track_deg: Some(fix.track_deg),
            ground_speed_kt: fix.ground_speed_kt,
            ..other(sensed, ident, [90.0, 0.1, -900.0])
        };
        let mut climbing = near(sensed, "UP");
        climbing.vs_fpm = 1_200.0;
        let level = near(sensed, "LEVEL");
        let mut silent = near(sensed, "SILENT");
        silent.altitude_ft = None;
        sensed.traffic = Some(vec![climbing, level, silent]);
    };
    // Heights are compared by the air data, so three satellites are enough.
    for flat in [false, true] {
        assert!(flier.failures.switch("gps-three-satellites", flat));
        flier.fly(0.1);
        let found = threats(&flier);
        assert_eq!(found[0], ("UP", Threat::Alert), "{flat}");
        assert!(found.contains(&("LEVEL", Threat::Near)), "{flat}");
        assert!(found.contains(&("SILENT", Threat::Near)), "{flat}");
    }
}

#[test]
fn traffic_not_heard_of_for_twelve_seconds_is_taken_away() {
    fn heard_of(sensed: &mut Sensed, age_s: f64) {
        let traffic = other(sensed, "N1", [0.0, 4.0, 700.0]);
        sensed.traffic = Some(vec![Traffic { age_s, ..traffic }]);
    }
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut seen = |fault: fn(&mut Sensed)| {
        flier.fault = fault;
        flier.fly(0.1);
        flier.suite.hazards.traffic.len()
    };
    assert_eq!(seen(|sensed| heard_of(sensed, 11.9)), 1);
    assert_eq!(seen(|sensed| heard_of(sensed, 12.0)), 0);
}

#[test]
fn each_altitude_mode_leaves_out_its_heights_but_never_a_threat() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| {
        let heights = [
            ("U91", 9_100.0),
            ("U89", 8_900.0),
            ("U28", 2_800.0),
            ("U26", 2_600.0),
            ("D26", -2_600.0),
            ("D28", -2_800.0),
            ("D89", -8_900.0),
            ("D91", -9_100.0),
        ];
        let at = |(ident, above)| other(sensed, ident, [0.0, 8.0, above]);
        sensed.traffic = Some(heights.map(at).to_vec());
    };
    flier.altitude_ft = 9_500.0;
    let all = ["U91", "U89", "U28", "U26", "D26", "D28", "D89", "D91"];
    // To 2700 feet on the usual sides, and to 9000 on the one that is looked at.
    let modes = [
        (AltitudeMode::Unrestricted, &all[..]),
        (AltitudeMode::Normal, &all[3..5]),
        (AltitudeMode::Above, &all[1..5]),
        (AltitudeMode::Below, &all[3..7]),
    ];
    for (altitude, expected) in modes {
        let setup = TrafficSetup {
            altitude,
            ..TrafficSetup::default()
        };
        set_up(&mut flier, setup);
        flier.fly(0.1);
        let shown: Vec<_> = threats(&flier)
            .into_iter()
            .map(|(ident, _)| ident)
            .collect();
        assert_eq!(shown, expected, "{altitude:?}");
    }
}

#[test]
fn without_its_page_the_alerts_are_on_and_the_heights_normal() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| {
        let ahead = other(sensed, "N1", [90.0, 0.1, 0.0]);
        sensed.traffic = Some(vec![ahead, other(sensed, "U8", [0.0, 8.0, 8_000.0])]);
    };
    let quiet = TrafficSetup {
        alerts: false,
        altitude: AltitudeMode::Above,
        ..TrafficSetup::default()
    };
    set_up(&mut flier, quiet);
    flier.fly(0.1);
    assert_eq!(
        threats(&flier),
        [("N1", Threat::Near), ("U8", Threat::Other)]
    );
    assert_eq!(heard(&flier, Sound::Traffic), 0);
    set_up(
        &mut flier,
        TrafficSetup {
            page: false,
            ..quiet
        },
    );
    flier.fly(0.1);
    assert_eq!(threats(&flier), [("N1", Threat::Alert)]);
    assert_eq!(heard(&flier, Sound::Traffic), 1);
}

#[test]
fn the_voice_comes_with_each_further_alert() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| sensed.traffic = Some(vec![other(sensed, "N1", [90.0, 0.1, 0.0])]);
    flier.fly(5.0);
    assert_eq!(heard(&flier, Sound::Traffic), 1);
    flier.send(Command::Alert(AlertCommand::SilenceTraffic));
    assert!(flier.suite.hazards.traffic_silenced);
    flier.fault = |sensed| {
        let two = ["N1", "N2"].map(|ident| other(sensed, ident, [90.0, 0.1, 0.0]));
        sensed.traffic = Some(two.to_vec());
    };
    flier.fly(5.0);
    assert_eq!(heard(&flier, Sound::Traffic), 2);
    assert!(!flier.suite.hazards.traffic_silenced, "another one is news");
    flier.fault = |_| {};
    flier.fly(1.0);
    assert!(flier.suite.hazards.traffic_alert().is_none());
}

#[test]
fn the_service_is_called_when_it_comes_and_when_it_goes() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| sensed.data_link.uplink = true;
    flier.fly(1.0);
    assert_eq!(
        heard(&flier, Sound::Traffic),
        1,
        "a ground station came in range"
    );
    for (fault, calls) in [
        (
            (|sensed| sensed.data_link.state = ReceiverState::Failed) as fn(&mut Sensed),
            1,
        ),
        (|sensed| sensed.data_link.state = ReceiverState::Standby, 1),
        (|_| {}, 1),
        (
            |sensed| sensed.data_link.state = ReceiverState::Unavailable,
            2,
        ),
    ] {
        flier.fault = fault;
        flier.fly(1.0);
        assert_eq!(heard(&flier, Sound::TrafficLost), calls);
    }
    let mut sound = flier.suite.settings.sound;
    sound.traffic_lost = false;
    flier.send(Command::Set(Setting::Sound(sound)));
    flier.fault = |_| {};
    flier.fly(1.0);
    flier.fault = |sensed| sensed.data_link.state = ReceiverState::Failed;
    flier.fly(1.0);
    assert_eq!(
        heard(&flier, Sound::TrafficLost),
        2,
        "the call is turned off"
    );
    assert!(flier.suite.sensed.traffic.is_none());
}

#[test]
fn it_is_seen_how_another_moves_relative_to_the_aircraft() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    // Ahead on the same track and slower: it is being overtaken.
    flier.fault = |sensed| {
        let fix = sensed.gps.unwrap();
        let mut ahead = other(sensed, "N1", [fix.track_deg, 2.0, 0.0]);
        ahead.track_deg = Some(fix.track_deg);
        ahead.ground_speed_kt = fix.ground_speed_kt - 30.0;
        sensed.traffic = Some(vec![ahead]);
    };
    flier.fly(0.1);
    let track = &flier.suite.hazards.traffic[0];
    assert!((track.closing_kt().unwrap() - 30.0).abs() < 0.5);
    let [north, east] = track.place_in_nm(120.0).unwrap();
    assert!(
        north.abs() < 0.05 && (east - 1.0).abs() < 0.05,
        "{north} {east}"
    );
}
