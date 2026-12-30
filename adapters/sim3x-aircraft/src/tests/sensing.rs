//! What the avionics make of the sensors, against where the aeroplane truly is.

use sim_core::analog::auxiliary::EngineSources;
use sim_core::{AirframeArticulation, EngineReadout};
use sim_geo::LocalFrame;
use sim3x_avionics::aircraft::CoDetector;
use sim3x_avionics::command::{AudioSwitch, RadioCommand};
use sim3x_avionics::sensed::Satellite;
use sim3x_avionics::sensed::failures::{AirDataFailure, Failure, StandbyFailure};

use sim3x_lines::{Latitude, Longitude, Seconds};
use sim3x_navigator::SkyAsked;

use super::*;
use crate::satellites;

const HALF_A_DAY_S: f64 = 43_200.0;
const NO_STANDBY: Failure = Failure::Standby(StandbyFailure::Lost);

#[test]
fn the_displays_show_the_flight_the_aeroplane_makes() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.fly(20.0);
    let suite = &flown.deck.suite;
    let state = flown.board.true_state();
    let frame = LocalFrame::at(&flown.position());
    let velocity = frame.ecef_to_ned_vector(state.velocity_ecef);
    let knots = velocity.x.hypot(velocity.y) * 3_600.0 / 1_852.0;
    let fix = suite.sensed.gps.unwrap();
    assert!((fix.ground_speed_kt - knots).abs() < 1.5);
    assert!((fix.altitude_ft.unwrap() - flown.height_ft()).abs() < 30.0);
    assert!(fix.at.distance_nm(flown.place()) < 0.01);
    let air = suite.sensed.air.unwrap();
    assert!((air.pressure_alt_ft - flown.height_ft()).abs() < 40.0);
    assert!((air.vs_fpm + velocity.z * FEET_PER_METRE * 60.0).abs() < 60.0);
    assert!((85.0..115.0).contains(&air.ias_kt), "{} kt", air.ias_kt);
    let aoa = air.aoa.unwrap();
    assert!((0.1..0.5).contains(&aoa), "cruise uses {aoa} of the lift");
    let attitude = suite.sensed.attitude.unwrap();
    assert!((attitude.normal_g - 1.0).abs() < 0.1);
    assert!(attitude.lateral_g.abs() < 0.05);
    let heading_true = attitude.heading_deg.unwrap() + sim3x_avionics::demo::VARIATION_DEG;
    let track = velocity.y.atan2(velocity.x).to_degrees();
    assert!(wrap_180(heading_true - track).abs() < 6.0);
    let engine = &suite.sensed.engine;
    assert!((1_800.0..2_800.0).contains(&engine.rpm.unwrap()));
    assert!(engine.fuel_flow_gph.unwrap() > 4.0);
    assert!(engine.fuel_left_gal.unwrap() > 5.0 && engine.fuel_right_gal.unwrap() > 5.0);
    assert!(!suite.sensed.on_ground);
}

#[test]
fn a_probe_that_feels_no_air_has_not_failed() {
    let mut flown = Flown::at(FIELD, 70.0);
    let incidence = |flown: &Flown| flown.deck.suite.sensed.air.unwrap().aoa;
    let failed = |flown: &Flown| {
        let mut crew = flown.deck.suite.alerts.crew.iter();
        crew.any(|alert| alert.text == "AOA FAIL")
    };
    assert!(incidence(&flown) > Some(0.1) && !failed(&flown));
    // As slow as in the first seconds of a takeoff run.
    flown.broken.pitot_m_s = CRUISE_M_S - 8.0;
    flown.fly(1.0);
    let ias_kt = flown.deck.suite.sensed.air.unwrap().ias_kt;
    assert!((5.0..25.0).contains(&ias_kt), "{ias_kt} kt");
    assert_eq!(incidence(&flown), Some(0.0));
    assert!(!failed(&flown));
    let probe = Failure::AirData(AirDataFailure::AngleOfAttack);
    flown.deck.failures.fail(probe);
    flown.fly(1.0);
    assert!(
        failed(&flown),
        "it has failed now, however slow the aircraft is"
    );
}

#[test]
fn the_attitude_reference_aligns_itself_within_the_first_minute() {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.deck = Installation::new(Suite::new(c172s("N12345")), 0.0);
    flown.fly(5.0);
    let suite = &flown.deck.suite;
    let done = suite.sensed.aligning.unwrap();
    assert!((0.1..0.4).contains(&done), "{done}");
    assert!(suite.sensed.attitude.is_none() && suite.sensed.air.is_some());
    // The probe in the air stream does not wait for it.
    let failed = |suite: &Suite| {
        let mut crew = suite.alerts.crew.iter();
        crew.any(|alert| ["AHRS FAIL", "AOA FAIL"].contains(&alert.text.as_str()))
    };
    assert!(!failed(suite), "neither has failed");
    flown.fly(55.0);
    let suite = &flown.deck.suite;
    assert_eq!(suite.sensed.aligning, None);
    assert!(suite.sensed.attitude.is_some() && !failed(suite));
}

#[test]
fn the_fuel_computer_begins_with_the_tanks_and_then_keeps_its_own_count() {
    let mut flown = Flown::at(FIELD, 0.0);
    let engine = &flown.deck.suite.sensed.engine;
    let tanks = engine.fuel_left_gal.unwrap() + engine.fuel_right_gal.unwrap();
    let counted = flown.deck.suite.engine.fuel_remaining().unwrap();
    assert!((counted - tanks).abs() < 0.2, "{counted} {tanks}");
    // What was kept from the last flight stands, whatever the tanks say.
    let mut kept = flown.deck.suite.engine.log();
    kept.fuel_remaining_gal = Some(12.0);
    let mut suite = Suite::new(c172s("N12345"));
    suite.engine.restore(&kept);
    flown.deck = Installation::new(suite, WARM_S);
    flown.fly(5.0);
    let counted = flown.deck.suite.engine.fuel_remaining().unwrap();
    assert!((11.9..=12.0).contains(&counted), "{counted}");
}

/// Whoever filled the tanks did not do it in flight.
#[test]
fn a_fuel_count_that_was_lost_is_not_taken_from_the_tanks() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.fly(5.0);
    assert!(flown.deck.failures.switch("probe-fuel-flow", true));
    flown.fly(3.0);
    assert_eq!(flown.deck.suite.engine.fuel_remaining(), None);
    assert!(flown.deck.failures.switch("probe-fuel-flow", false));
    flown.fly(5.0);
    assert!(flown.deck.suite.sensed.engine.fuel_left_gal.is_some());
    assert_eq!(flown.deck.suite.engine.fuel_remaining(), None);
}

#[test]
fn a_detector_in_the_cabin_measures_the_pressure_outside() {
    let mut flown = Flown::at(FIELD, 0.0);
    assert_eq!(flown.deck.suite.sensed.cabin, None, "none is fitted");
    flown.deck.suite.aircraft.fitted.co_detector = Some(CoDetector::default());
    // Its sensor is its own.
    flown.broken.static_port = true;
    flown.fly(1.0);
    let sensed = &flown.deck.suite.sensed;
    let (cabin, standby) = (sensed.cabin.unwrap(), sensed.standby.unwrap());
    let outside_ft = standby.air.unwrap().pressure_alt_ft;
    assert!((cabin.altitude_ft - outside_ft).abs() < 60.0, "{cabin:?}");
    assert!(cabin.co_ppm < 1.0);
}

#[test]
fn a_landing_gear_that_is_still_moving_is_not_down() {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.deck.suite.aircraft.fitted.retractable_gear = true;
    let down = |flown: &Flown| {
        let alerts = flown.deck.suite.alerts.crew.iter();
        alerts.filter(|alert| alert.text == "GEAR DOWN").count() == 1
    };
    flown.fly(0.1);
    assert!(down(&flown), "this aeroplane's does not move");
    flown.gear_out = Some(0.9);
    flown.fly(0.1);
    assert!(!down(&flown));
}

#[test]
fn the_photocell_feels_the_day() {
    let flown = Flown::at(FIELD, 0.0);
    let lux = flown.deck.suite.sensed.cockpit_lux.unwrap();
    let at = flown.position();
    let place = LatLon::new(at.lat_rad.to_degrees(), at.lon_rad.to_degrees());
    assert!((lux - sim3x_stations::on_the_panel_lux(place, START_UNIX_S)).abs() < 0.1 * lux);
}

/// The user can choose an hour for the sky by hand. The screens dim by what is seen outside, and the
/// clock goes on by the flight.
#[test]
fn the_photocell_feels_the_sky_that_is_drawn() {
    let mut flown = Flown::at(FIELD, 0.0);
    let read = |flown: &Flown| {
        let sensed = &flown.deck.suite.sensed;
        (sensed.cockpit_lux.unwrap(), sensed.utc_s.unwrap())
    };
    let (day, before_s) = read(&flown);
    flown.chosen_sky_s = Some(START_UNIX_S + HALF_A_DAY_S);
    flown.step();
    let (night, after_s) = read(&flown);
    assert!(night < 1.0 && day > 1_000.0, "{day} lx, then {night} lx");
    assert!((0.0..1.0).contains(&(after_s - before_s)), "the clock");
    flown.chosen_sky_s = None;
    flown.step();
    let (day_again, _) = read(&flown);
    assert!((day_again - day).abs() < 0.01 * day);
}

#[test]
fn the_sky_holds_enough_satellites_everywhere_all_day() {
    for latitude in [-60.0, 0.0, 39.0, 70.0] {
        for hour in 0..24 {
            let sky = satellites::predicted(SkyAsked {
                latitude: Latitude::new(latitude).unwrap(),
                longitude: Longitude::new(-75.0).unwrap(),
                utc: Seconds::new(START_UNIX_S + f64::from(hour) * 3_600.0).unwrap(),
            });
            let used = sky
                .iter()
                .filter(|satellite| satellite.gives_distance())
                .count();
            assert!(
                (5..=14).contains(&used),
                "{used} at {latitude} after {hour} h"
            );
        }
    }
}

#[test]
fn a_failed_static_port_takes_the_air_data_and_the_autopilot_away() {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.engage_level();
    flown.deck.failures.fail(NO_STANDBY);
    flown.broken.static_port = true;
    flown.step();
    assert!(flown.deck.suite.sensed.air.is_none());
    assert_eq!(flown.asked, ServoCommands::default());
}

#[test]
fn the_tanks_and_the_probes_are_read_in_the_displays_units() {
    let mut airframe = AirframeArticulation::default();
    let [left, right, ..] = &mut airframe.gauges.fuel_tanks_lbs;
    (*left, *right) = (Some(120.0), Some(60.0));
    let [first, ..] = &mut airframe.gauges.engines;
    *first = EngineReadout {
        rpm: 2_400.0,
        manifold_pressure_pa: 3_386.389 * 24.0,
        ..EngineReadout::default()
    };
    airframe.cockpit.trim_norm = [0.0, -0.25, 0.0];
    let engine = crate::engine::sense(&airframe, &Electrics::default());
    assert_eq!(engine.fuel_left_gal, Some(20.0));
    assert_eq!(engine.fuel_right_gal, Some(10.0));
    assert!((engine.manifold_inhg.unwrap() - 24.0).abs() < 1e-9);
    assert_eq!(engine.pitch_trim, Some(0.25));
}

/// The simulator puts a figure in the place of each of these that its aircraft does not have.
#[test]
fn a_gauge_that_the_aircraft_does_not_have_shows_no_figure() {
    let sense = |sources| {
        let mut airframe = AirframeArticulation::default();
        let [first, ..] = &mut airframe.gauges.engines;
        *first = EngineReadout {
            sources,
            rpm: 2_400.0,
            ..EngineReadout::default()
        };
        let engine = crate::engine::sense(&airframe, &Electrics::default());
        [
            engine.rpm.is_some(),
            engine.egt_f.iter().all(Option::is_some),
            engine.fuel_flow_gph.is_some(),
            engine.oil_psi.is_some(),
            engine.oil_f.is_some(),
        ]
    };
    for nth in 0..5 {
        let has = |place| place == nth;
        let sources = EngineSources {
            rpm: has(0),
            egt: has(1),
            flow: has(2),
            pressure: has(3),
            temperature: has(4),
        };
        assert_eq!(sense(sources), [0, 1, 2, 3, 4].map(has));
    }
}

/// Flies in over Wilmington's outer marker for a minute, and gives how long it was heard,
/// seconds, and from how far off, nautical miles.
fn over_the_outer_marker(high: bool) -> [f64; 2] {
    const OUTER: LatLon = LatLon::new(39.581_21, -75.613_89);
    const APPROACH_DEG: f64 = 5.0;
    let mut flown = Flown::at(OUTER.moved(APPROACH_DEG + 180.0, 1.5), APPROACH_DEG);
    if high {
        flown.send(Command::Radio(RadioCommand::Audio(AudioSwitch::MarkerHigh)));
    }
    let [mut seconds, mut farthest_nm] = [0.0_f64; 2];
    flown.watch(60.0, |flown| {
        if let Some(marker) = flown.deck.suite.sensed.marker {
            assert_eq!(marker, 0, "no other marker is near");
            seconds += STEP_S;
            farthest_nm = farthest_nm.max(flown.place().distance_nm(OUTER));
        }
    });
    [seconds, farthest_nm]
}

#[test]
fn the_outer_marker_sounds_as_the_aeroplane_passes_over_it() {
    let [seconds, farthest_nm] = over_the_outer_marker(false);
    assert!((3.0..20.0).contains(&seconds), "{seconds} s");
    assert!(farthest_nm < 0.35, "{farthest_nm} NM");
}

#[test]
fn high_sensitivity_hears_the_outer_marker_earlier_and_longer() {
    let [low_s, low_nm] = over_the_outer_marker(false);
    let [high_s, high_nm] = over_the_outer_marker(true);
    assert!(high_s > low_s + 1.0, "{high_s} s, on low {low_s} s");
    assert!(high_nm > low_nm, "from {high_nm} NM, on low {low_nm} NM");
}

/// It repeats its last word at every step, and that has the instant it was measured at.
#[test]
fn a_reference_that_falls_silent_is_not_flown_on() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.deck.failures.fail(NO_STANDBY);
    flown.engage_level();
    flown.fell_silent = flown.now();
    flown.broken.reference_silent = true;
    flown.fly(0.2);
    let sensed = &flown.deck.suite.sensed;
    assert!(sensed.attitude.is_some());
    assert!((sensed.ages.attitude_s - 0.2).abs() < 1e-6);
    flown.fly(0.1);
    let suite = &flown.deck.suite;
    assert!(suite.sensed.attitude.is_none() && !suite.afcs.is_engaged());
    assert!(suite.sensed.gps.is_some() && suite.sensed.air.is_some());
    flown.broken.reference_silent = false;
    flown.fly(1.0);
    assert!(flown.deck.suite.sensed.attitude.is_some());
}

#[test]
fn a_satellite_receiver_that_falls_silent_loses_the_place_and_the_time() {
    let mut flown = Flown::at(FIELD, 70.0);
    let has = |flown: &Flown| {
        let sensed = &flown.deck.suite.sensed;
        [sensed.gps.is_some(), sensed.utc_s.is_some()]
    };
    flown.fell_silent = flown.now();
    flown.broken.receiver_silent = true;
    flown.fly(1.9);
    assert_eq!(has(&flown), [true; 2]);
    flown.fly(0.2);
    assert_eq!(has(&flown), [false; 2]);
}

/// The clock of the avionics is the satellites', and the sun shines without it.
#[test]
fn before_the_first_fix_there_is_no_time_of_day() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.deck = Installation::new(Suite::new(c172s("N12345")), WARM_S);
    flown.broken.no_fix = true;
    flown.fly(1.0);
    let sensed = &flown.deck.suite.sensed;
    assert_eq!((sensed.utc_s, sensed.gps), (None, None));
    assert!(sensed.attitude.is_some() && sensed.cockpit_lux.is_some_and(|lux| lux > 0.0));
    assert!(
        !sensed.satellites.is_empty() && !sensed.satellites.iter().any(Satellite::gives_distance)
    );
    flown.broken.no_fix = false;
    flown.step();
    let told_s = flown.deck.suite.sensed.utc_s.unwrap();
    assert!((told_s - START_UNIX_S - flown.elapsed_s).abs() < 1e-3);
}

/// At the field the sea lies over 100 feet under the ellipsoid.
#[test]
fn the_satellites_give_the_height_above_the_sea_whatever_the_scenery_knows() {
    let mut flown = Flown::at(FIELD, 70.0);
    for without_a_sea in [false, true] {
        flown.without_a_sea = without_a_sea;
        flown.step();
        let shown_ft = flown.deck.suite.sensed.gps.unwrap().altitude_ft.unwrap();
        let off_ft = shown_ft - flown.height_ft();
        assert!(off_ft.abs() < 60.0, "{off_ft} ft off, {without_a_sea}");
    }
}

/// The filter of the vertical speed has begun anew when the port is free again.
#[test]
fn a_climb_is_known_at_once_where_the_satellites_tell_it() {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.engage_level();
    flown.send(Command::Select(Select::Altitude(6_000.0)));
    flown.hands.throttle = 1.0;
    flown.press(AfcsKey::VerticalSpeed);
    flown.press(AfcsKey::Wheel(5));
    flown.fly(30.0);
    let climbs = |flown: &Flown| flown.deck.suite.sensed.air.unwrap().vs_fpm;
    let before = climbs(&flown);
    assert!(before > 300.0, "climbs {before} fpm");
    let mut without_a_fix = flown.deck.clone();
    flown.broken.static_port = true;
    flown.step();
    flown.broken.static_port = false;
    flown.step();
    let after = climbs(&flown);
    assert!((after - before).abs() < 100.0, "{after} after {before} fpm");
    // The same with no satellites in reach.
    std::mem::swap(&mut flown.deck, &mut without_a_fix);
    flown.broken.no_fix = true;
    flown.broken.static_port = true;
    flown.step();
    flown.broken.static_port = false;
    flown.step();
    assert_eq!(climbs(&flown), 0.0, "nobody tells it yet");
    flown.fly(0.6);
    let found = climbs(&flown);
    assert!((found - before).abs() < 150.0, "{found} after {before} fpm");
}
