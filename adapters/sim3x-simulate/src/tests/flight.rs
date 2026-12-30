//! The flight deck on a whole flight.

use sim_core::VehicleState;
use sim3x_aircraft::Installation;
use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::earth::{FEET_PER_METRE, LatLon, wrap_180, wrap_360};
use sim3x_avionics::sensed::{Reception, Yoke};
use sim3x_avionics::suite::afcs::Lateral;
use sim3x_panel::CrewAction;

use super::*;

fn heading_deg(bench: &Bench) -> f64 {
    sensed(bench).attitude.unwrap().heading_deg.unwrap()
}

/// Engages the autopilot on a heading `turn_deg` to the right of the present one, which it
/// returns.
fn engage_heading(bench: &mut Bench, turn_deg: f64) -> f64 {
    let selected = wrap_360(heading_deg(bench) + turn_deg);
    let deck = deck_mut(bench);
    deck.command(Command::Select(Select::Heading(selected)))
        .unwrap();
    for key in [AfcsKey::Autopilot, AfcsKey::Heading, AfcsKey::Altitude] {
        deck.command(Command::Afcs(key)).unwrap();
    }
    selected
}

/// The avionics with their units and the aircraft, to compare bit for bit.
fn all(bench: &Bench) -> (Installation, VehicleState) {
    let installation = deck(bench).unwrap().installation.clone();
    (installation, bench.vehicle_state())
}

#[test]
fn only_the_tail_with_the_flight_deck_has_it() {
    let mut bench = n642sp(Options::default());
    assert_eq!(suite(&bench).aircraft.registration, "N642SP");
    bench.wear("n172sp").unwrap();
    fly(&mut bench, 0.1);
    assert!(deck(&bench).is_none(), "the other tail flies with dials");
    bench.wear("n642sp").unwrap();
    fly(&mut bench, 0.1);
    assert!(deck(&bench).is_some());
}

#[test]
fn the_displayed_flight_is_the_one_flown() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 5.0);
    let sensed = sensed(&bench);
    let place = sim_geo::ecef_to_geodetic(bench.vehicle_state().position_ecef);
    let at = LatLon::new(place.lat_rad.to_degrees(), place.lon_rad.to_degrees());
    let shown = sensed.gps.unwrap();
    assert!(shown.at.distance_nm(at) < 0.02, "{:?} at {at:?}", shown.at);
    let geoid_m = sim_geo::egm96_undulation_m(place.lat_rad, place.lon_rad);
    let height_ft = (place.height_m - geoid_m) * FEET_PER_METRE;
    assert!((shown.altitude_ft.unwrap() - height_ft).abs() < 60.0);
    let air = sensed.air.unwrap();
    assert!(air.ias_kt > 60.0, "{} knots", air.ias_kt);
    assert!(sensed.engine.rpm.unwrap_or_default() > 1_000.0);
}

/// The simulator's receiver uses corrections over the field, and those that send them hang low in
/// the west. They are 131 to 133, and shown less 87.
#[test]
fn the_satellites_are_those_that_the_aircraft_hears() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 5.0);
    let sensed = sensed(&bench);
    assert!(sensed.gps.unwrap().augmented);
    let satellites = &sensed.satellites;
    let used = satellites.iter().filter(|seen| seen.gives_distance());
    assert!(used.clone().count() >= 5, "{satellites:?}");
    for seen in used {
        let signal_db_hz = seen.signal_db_hz.unwrap();
        assert!((34.0..50.0).contains(&signal_db_hz), "{seen:?}");
        assert!(seen.is_corrected, "{seen:?}");
    }
    let sender = satellites.iter().rfind(|seen| seen.sends_corrections());
    let sender = sender.unwrap();
    assert!((44..=46).contains(&sender.prn), "{sender:?}");
    assert!((180.0..270.0).contains(&sender.azimuth_deg), "{sender:?}");
    assert_eq!(sender.reception, Reception::Used);
}

#[test]
fn the_autopilot_of_the_panel_flies_the_aircraft() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 2.0);
    let selected = engage_heading(&mut bench, 60.0);
    fly(&mut bench, 60.0);
    let afcs = &suite(&bench).afcs;
    assert!(afcs.is_engaged(), "the autopilot stayed on");
    assert_eq!(afcs.lateral(), Some(Lateral::Heading));
    let off = wrap_180(heading_deg(&bench) - selected);
    assert!(off.abs() < 3.0, "{off} degrees off the selected heading");
}

/// The simulator's flight controller, which drives the servos, has a unit of its own to tell the
/// level by.
#[test]
fn the_autopilot_holds_the_altitude_it_was_given() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 2.0);
    engage_heading(&mut bench, 0.0);
    fly(&mut bench, 90.0);
    let suite = suite(&bench);
    let off_ft = suite.flight.altitude_ft.unwrap() - suite.afcs.reference().unwrap().number();
    assert!(off_ft.abs() < 6.0, "{off_ft} ft off the altitude");
}

/// A frame of the window may take longer than the pilot over the switch.
#[test]
fn a_tap_on_the_trim_switch_between_two_steps_takes_the_autopilot_off() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 2.0);
    engage_heading(&mut bench, 0.0);
    fly(&mut bench, 1.0);
    assert!(suite(&bench).afcs.is_engaged());
    for trim in [1, 0] {
        let disconnect = false;
        deck_mut(&mut bench).work(CrewAction::Hold(Yoke { disconnect, trim }));
    }
    fly(&mut bench, 0.1);
    assert!(!suite(&bench).afcs.is_engaged(), "the tap was lost");
    assert!(!sensed(&bench).servos.trim_switch, "it is free again");
}

#[test]
fn the_key_to_talk_with_sends_on_the_radio_that_was_chosen() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 1.0);
    assert_eq!(sensed(&bench).com_transmitting, [false; 2]);
    bench.avionics_mut().unwrap().hold_talk_key(true);
    fly(&mut bench, 0.1);
    assert_eq!(sensed(&bench).com_transmitting, [true, false]);
    let second = Command::Radio(RadioCommand::Microphone(1));
    deck_mut(&mut bench).command(second).unwrap();
    fly(&mut bench, 0.1);
    assert_eq!(sensed(&bench).com_transmitting, [false, true]);
    bench.avionics_mut().unwrap().hold_talk_key(false);
    fly(&mut bench, 0.1);
    assert_eq!(sensed(&bench).com_transmitting, [false; 2]);
}

#[test]
fn the_avionics_do_not_depend_on_the_length_of_a_frame() {
    let mut bench = n642sp(Options::default());
    bench.fly(1.0, 0.25, CRUISE).unwrap();
    engage_heading(&mut bench, 30.0);
    bench.fly(8.5, 0.25, CRUISE).unwrap();
    let long_frames = all(&bench);
    // The same flight over again, as each one starts at the hour it is flown.
    let back_s = bench.rewind(8.0).unwrap();
    bench.fly(back_s, 0.125, CRUISE).unwrap();
    assert_eq!(all(&bench), long_frames);
}

#[test]
fn rewinding_takes_the_avionics_and_the_servos_back() {
    let mut bench = n642sp(Options::default());
    // The range at Smyrna, whose signal the receiver works out anew as the aircraft moves.
    let tune = RadioCommand::Active(TunerId::Nav(0), 111_400);
    deck_mut(&mut bench).command(Command::Radio(tune)).unwrap();
    bench.fly(2.0, 0.25, CRUISE).unwrap();
    engage_heading(&mut bench, 45.0);
    bench.fly(6.0, 0.25, CRUISE).unwrap();
    let live = all(&bench);
    let back_s = bench.rewind(4.0).unwrap();
    let earlier = suite(&bench).clone();
    assert_ne!(earlier.sensed.nav[0], live.0.suite.sensed.nav[0]);
    assert!(earlier.sensed.nav[0].is_some());
    assert!(earlier.afcs.is_engaged());
    bench.fly(back_s, 0.25, CRUISE).unwrap();
    assert_eq!(all(&bench), live, "the same flight, bit for bit");
}

#[test]
fn the_database_stands_on_the_ground_the_wheels_stand_on() {
    let mut bench = n642sp(Options::default());
    bench.stand_at("KDOV").unwrap();
    fly(&mut bench, 1.0);
    let deck = deck(&bench).unwrap();
    let shown = deck.suite().sensed.gps.unwrap();
    let ground_ft = deck.database().terrain_ft(shown.at).unwrap();
    let above_ft = shown.altitude_ft.unwrap() - ground_ft;
    assert!(
        (0.0..25.0).contains(&above_ft),
        "standing {above_ft} ft above the terrain model"
    );
}
