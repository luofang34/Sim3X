//! Live hazard and service summaries fed from the display into the navigator.

use alloc::borrow::ToOwned;
use alloc::vec;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::sensed::{
    Advisory, AdvisoryKind, DataLink, Metar, ReceiverState, Traffic, Weather, WeatherGrid,
};
use sim3x_avionics::suite::hazards::{Threat, TrafficTrack};
use sim3x_navigator::{TrafficAlertKind, TrafficLink, WxCategory};

use super::*;

#[test]
fn stack_hazards_summarizes_traffic_terrain_and_weather() {
    let mut bench = Bench::new();
    bench.wait(10.0);
    let mut suite = bench.suite.clone();
    suite.sensed.data_link = DataLink {
        state: ReceiverState::Operating,
        uplink: true,
        stations: vec![],
    };
    suite.hazards.traffic = vec![TrafficTrack {
        traffic: Traffic {
            ident: "N999XY".to_owned(),
            at: LatLon::new(45.0, -122.0),
            vs_fpm: 700.0,
            ..Traffic::default()
        },
        threat: Threat::Alert,
        distance_nm: 2.5,
        bearing_deg: 90.0,
        above_ft: Some(400.0),
        relative_kt: None,
    }];
    suite.flight.above_ground_ft = Some(1_500.0);
    suite.sensed.weather = Some(Weather {
        metars: vec![Metar {
            ident: "KSLE".to_owned(),
            at: LatLon::new(44.91, -123.0),
            text: "KSLE 10SM CLR".to_owned(),
            ceiling_ft: None,
            visibility_sm: Some(10.0),
            wind_deg: Some(270.0),
            wind_kt: 8.0,
            gust_kt: None,
            altimeter_inhg: Some(29.92),
            temperature_c: Some(15.0),
            dewpoint_c: Some(8.0),
            age_min: 2.0,
        }],
        advisories: vec![Advisory {
            kind: AdvisoryKind::FlightRestriction { active: true },
            text: "TFR".to_owned(),
            outline: vec![],
            height_ft: None,
            age_min: 1.0,
        }],
        regional: sim3x_avionics::sensed::RadarLoop {
            newest: Some(WeatherGrid::default()),
            before: vec![],
        },
        ..Weather::default()
    });
    let feed = bench.stack.hazards(&suite);
    assert_eq!(feed.traffic_link, TrafficLink::Full);
    assert_eq!(feed.traffic_count, 1);
    let first = feed.traffic[0].unwrap();
    assert_eq!(first.ident.as_str(), "N999XY");
    assert_eq!(first.alert, TrafficAlertKind::Alert);
    assert_eq!(first.climbing, Some(true));
    assert_eq!(feed.terrain.above_ground_ft, Some(1_500.0));
    assert!(feed.weather.is_active && feed.weather.has_radar);
    assert_eq!(feed.weather.tfr_count, 1);
    assert_eq!(feed.weather.metar_count, 1);
    let metar = feed.weather.metars[0].unwrap();
    assert_eq!(metar.category, WxCategory::Vfr);
    assert_eq!(metar.summary.as_str(), "10SM CLR 8kt");
}
