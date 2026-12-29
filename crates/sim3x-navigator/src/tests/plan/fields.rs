//! The values that the crew can choose for a field (table 1-1).

use sim3x_lines::{Guidance as Signal, NavSignal};

use super::guidance::{degrees, flying, leg};
use sim3x_lines::Height;

use super::*;
use crate::tests::receiving::{ident, localizer};

/// What is shown for the value that is called so in the table.
fn value(bench: &Bench, name: &str) -> Option<FieldValue> {
    let data = FieldData::ALL.iter().find(|data| data.as_str() == name);
    bench.unit.value_of(Field::Data(*data.unwrap()))
}

fn plan_to_an_airport() -> Bench {
    let mut bench = flying(leg(), setup());
    bench.inputs.plan = Some(Plan {
        airport: Some(Apart {
            direction: degrees(200.0),
            distance: miles(12.5).unwrap(),
        }),
        ..plan(&["KTWF", "KPUC"], Some(1))
    });
    bench.wait(STEP_S);
    bench
}

#[test]
fn it_tells_how_far_the_aircraft_is_off_its_line_and_its_track() {
    let mut bench = flying(leg(), setup());
    let across = |bench: &Bench| value(bench, "XTK");
    assert_eq!(across(&bench), Some(FieldValue::CrossTrack(0.4)));
    // It goes along 098 and wants 100.
    let error = |bench: &Bench| value(bench, "TKE");
    assert_eq!(error(&bench), Some(FieldValue::TrackError(-2.0)));
    for (track, wanted, right) in [
        (355.0, 10.0, -15.0),
        (10.0, 355.0, 15.0),
        (190.0, 5.0, -175.0),
        (5.0, 190.0, 175.0),
    ] {
        let mut leg = leg();
        leg.guidance.as_mut().unwrap().track = degrees(wanted);
        bench.inputs.leg = Some(leg);
        let report = bench.inputs.satellites.report.as_mut().unwrap();
        report.track = Direction::new(track).ok();
        bench.wait(STEP_S);
        assert_eq!(error(&bench), Some(FieldValue::TrackError(right)));
    }
    bench.inputs.satellites.report = None;
    bench.wait(60.0);
    assert_eq!((across(&bench), error(&bench)), (None, None));
}

// Table 1-1: from the airport, and straight.
#[test]
fn it_tells_where_the_aircraft_is_from_the_last_airport_of_the_plan() {
    let mut bench = plan_to_an_airport();
    let magnetic = Angle {
        direction: degrees(211.0),
        from: NavAngle::Magnetic,
    };
    let apart = FieldValue::Apart(magnetic, miles(12.5).unwrap());
    assert_eq!(value(&bench, "B/D APT"), Some(apart));
    bench.inputs.satellites.report = None;
    bench.wait(60.0);
    assert_eq!(value(&bench, "B/D APT"), None);
}

#[test]
fn it_tells_the_frequencies_in_use() {
    let bench = Bench::new();
    let radios = &bench.unit.memory().radios;
    let both = [
        radios.channels(Side::Nav).active,
        radios.channels(Side::Com).active,
    ];
    assert!(matches!(both, [Frequency::Nav(_), Frequency::Com(_)]));
    assert_eq!(value(&bench, "NAV/COM"), Some(FieldValue::Radios(both)));
}

#[test]
fn it_tells_the_station_of_its_receiver_and_the_radial_or_the_course() {
    let mut bench = Bench::new();
    let frequency = bench.unit.memory().radios.channels(Side::Nav).active;
    let tuned = Received {
        frequency,
        station: None,
        direction: None,
    };
    let shown = |bench: &Bench| value(bench, "VOR/LOC");
    assert_eq!(shown(&bench), Some(FieldValue::Received(tuned)));
    let signal = localizer(frequency.khz(), "IABC");
    let range = NavSignal {
        guidance: Signal::Vor {
            radial: degrees(45.0),
        },
        ..signal
    };
    for (signal, deg) in [(signal, 90.0), (range, 45.0)] {
        bench.inputs.nav_received = Some(signal);
        bench.wait(60.0);
        let known = Received {
            station: Some(ident("IABC")),
            direction: Direction::new(deg).ok(),
            ..tuned
        };
        assert_eq!(shown(&bench), Some(FieldValue::Received(known)));
    }
    bench.inputs.faults.nav.is_silent = true;
    bench.wait(STEP_S);
    assert_eq!(shown(&bench), None);
}

// 190-01115-01 Rev. BA, sec. 31.4.22.
#[test]
fn it_tells_the_temperatures_that_the_display_measures() {
    let mut bench = Bench::new();
    let both = |bench: &Bench| ["OAT (static)", "OAT (total)"].map(|name| value(bench, name));
    assert_eq!(both(&bench), [None, None]);
    bench.inputs.sensors = Sensors {
        static_c: Some(7.5),
        total_c: Some(9.0),
        true_kt: None,
        indicated_kt: None,
        altitude_ft: None,
        setting_inhg: None,
    };
    bench.wait(STEP_S);
    assert_eq!(
        both(&bench),
        [7.5, 9.0].map(|celsius| Some(FieldValue::Temperature(celsius)))
    );
}

// Sec. 14.6. The variation is 11 degrees to the west.
#[test]
fn the_wind_is_what_the_aircraft_does_not_do_by_itself() {
    let mut bench = flying(leg(), setup());
    let mut wind = |nose_deg: f64, true_kt: f64, (track_deg, ground_kt): (f64, f64)| {
        bench.inputs.heading = Direction::new(nose_deg).ok();
        bench.inputs.sensors.true_kt = Some(true_kt);
        let report = bench.inputs.satellites.report.as_mut().unwrap();
        report.track = Direction::new(track_deg).ok();
        report.ground_speed = GroundSpeed::new(ground_kt).ok();
        bench.wait(STEP_S);
        match value(&bench, "Wind") {
            Some(FieldValue::Wind(from, knots)) => [from.direction.get(), knots],
            other => panic!("{other:?}"),
        }
    };
    let is_near = |[deg, knots]: [f64; 2], known: [f64; 2]| {
        let [far_deg, far_kt] = [deg - known[0], knots - known[1]];
        assert!(far_deg.abs() < 1e-6 && far_kt.abs() < 1e-6, "{deg} {knots}");
    };
    // To the east against it, and to the north with it from the left.
    is_near(wind(101.0, 100.0, (90.0, 80.0)), [101.0, 20.0]);
    let drift = 30.0_f64.atan2(100.0).to_degrees();
    is_near(
        wind(11.0, 100.0, (drift, 100.0_f64.hypot(30.0))),
        [281.0, 30.0],
    );
    bench.inputs.sensors.true_kt = None;
    bench.wait(STEP_S);
    assert_eq!(value(&bench, "Wind"), None);
}

// Sec. 18.1.
#[test]
fn it_tells_the_safe_heights_and_wants_to_know_them_only_for_that() {
    let mut bench = flying(leg(), setup());
    let height = |feet: f64| Height::new(feet).ok();
    bench.inputs.safe = SafeHeights {
        around: height(3_200.0),
        route: height(5_100.0),
    };
    bench.wait(STEP_S);
    let shown = |feet: f64| height(feet).map(FieldValue::Height);
    assert_eq!(value(&bench, "MSA"), shown(3_200.0));
    assert_eq!(value(&bench, "ESA"), shown(5_100.0));
    assert!(!bench.unit.shows_safe_heights());
    for data in [FieldData::SafeAltitude, FieldData::MinimumSafeAltitude] {
        let mut kept = bench.unit.memory();
        kept.settings.field = Field::Data(data);
        assert!(Bench::of(kept, setup()).unit.shows_safe_heights());
        let mut kept = bench.unit.memory();
        kept.settings.navigation_fields[3] = Field::Data(data);
        assert!(Bench::of(kept, setup()).unit.shows_safe_heights());
    }
}
