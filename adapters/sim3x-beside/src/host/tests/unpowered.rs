//! An aircraft whose bus goes dead, with readings that stand still and look sound.

use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::suite::DisplayPower;
use sim3x_avionics::suite::afcs::AutopilotStatus;
use sim3x_avionics::suite::configuration::ConfigurationCommand;
use sim3x_avionics::suite::updates::{DatabaseCommand, DatabaseSlot};

use super::*;

impl Bench {
    /// Flies on with these `volts` on the bus.
    fn fly_at(&mut self, volts: f64, seconds: f64) {
        self.sensed.engine.volts = Some(volts);
        self.fly(seconds);
    }

    fn is_dark(&self) -> bool {
        !self.host.suite().status.display.is_on()
    }
}

#[test]
fn the_servos_let_go_at_once_and_the_panel_goes_dark() {
    let mut bench = Bench::engaged();
    bench.fly_at(0.0, FRAME.as_secs_f64());
    assert_eq!(bench.controls(), [true, false], "in the same frame");
    assert!(!bench.host.suite().afcs.is_engaged());
    assert!(!bench.is_dark());
    bench.fly_at(0.0, 0.6);
    assert!(bench.is_dark());
    assert!(bench.host.suite().sensed.attitude.is_none());
    let off = bench.host.suite().clone();
    let standard = bench.host.suite().selections.baro_inhg;
    let sent = bench.fake.0.borrow().baro_inhg.len();
    for command in [
        Command::Afcs(AfcsKey::Autopilot),
        Command::Radio(RadioCommand::Active(TunerId::Com(0), 124_350)),
        Command::Select(Select::Baro(30.12)),
        Command::Databases(DatabaseCommand::Slot(DatabaseSlot::Fixed)),
    ] {
        bench.command(command);
    }
    bench.fly_at(0.0, 30.0);
    for _ in 0..100 {
        bench.hear(Heard::Nothing);
    }
    assert_eq!(*bench.host.suite(), off, "nobody is there");
    assert_eq!(bench.host.suite().selections.baro_inhg, standard);
    assert_eq!(bench.fake.0.borrow().baro_inhg.len(), sent);
    assert_eq!(bench.controls(), [true, false]);
}

/// It shows no flight then, and has to lose its power all the same.
#[test]
fn a_display_in_its_configuration_mode_goes_dark_with_the_others() {
    let mut bench = Bench::engaged();
    bench.command(Command::Configure(ConfigurationCommand::Enter));
    bench.fly_at(28.0, 0.5);
    let display = |bench: &Bench| bench.host.suite().status.display;
    assert!(display(&bench).configuration().is_some());
    bench.fly_at(0.0, 1.0);
    assert_eq!(display(&bench), DisplayPower::Off);
    bench.fly_at(24.0, 1.0);
    assert_eq!(display(&bench), DisplayPower::On, "for the flight");
}

#[test]
fn a_dip_drops_the_autopilot_and_nothing_else() {
    let mut bench = Bench::engaged();
    bench.command(Command::Select(Select::Baro(30.12)));
    bench.fly_at(28.0, 1.0);
    let uptime_s = bench.host.suite().sensed.uptime_s;
    bench.fly_at(0.0, 0.4);
    assert!(!bench.is_dark());
    bench.fly_at(28.0, 1.0);
    let suite = bench.host.suite();
    assert!((suite.sensed.uptime_s - uptime_s - 1.4).abs() < 0.01);
    assert_eq!(suite.selections.baro_inhg, 30.12);
    assert!(!suite.afcs.is_engaged(), "the crew has to engage it again");
    assert!(suite.afcs.disconnected().is_some(), "and is told of it");
    // The key engages it again at once, and that ends the alert.
    bench.command(Command::Afcs(AfcsKey::Autopilot));
    bench.fly(1.0);
    assert!(bench.host.suite().afcs.disconnected().is_none());
    assert_eq!(bench.controls(), [true, false, true]);
}

#[test]
fn a_starter_drops_nothing() {
    let mut bench = Bench::engaged();
    bench.fly_at(11.0, 5.0);
    assert!(bench.host.suite().afcs.is_engaged());
    assert_eq!(bench.controls(), [true]);
}

#[test]
fn the_avionics_start_when_the_power_is_back() {
    let mut bench = Bench::engaged();
    bench.fly_at(0.0, 20.0);
    bench.fly_at(24.0, 1.0);
    assert!(!bench.is_dark());
    let suite = bench.host.suite();
    assert!(suite.sensed.uptime_s < 1.1, "{}", suite.sensed.uptime_s);
    assert!(suite.sensed.attitude.is_none() && suite.status.aligning);
    assert!(suite.sensed.air.is_some());
    assert!(!suite.afcs.is_engaged());
    bench.fly(15.0);
    bench.command(Command::Afcs(AfcsKey::Autopilot));
    bench.fly(1.0);
    assert!(
        !bench.host.suite().afcs.is_engaged(),
        "the reference finds its level first"
    );
    bench.fly(15.0);
    let suite = bench.host.suite();
    assert!(suite.sensed.attitude.is_some() && !suite.status.aligning);
    assert_eq!(bench.controls(), [true, false]);
    bench.command(Command::Afcs(AfcsKey::Autopilot));
    bench.fly(1.0);
    assert_eq!(bench.controls(), [true, false, true]);
}

#[test]
fn a_flight_that_begins_with_the_battery_off_begins_in_the_dark() {
    let mut bench = Bench::new();
    bench.fly_at(0.0, FRAME.as_secs_f64());
    assert!(bench.is_dark());
    bench.fly_at(0.0, 5.0);
    assert!(bench.is_dark() && bench.fake.0.borrow().baro_inhg.is_empty());
    bench.fly_at(24.0, 1.0);
    assert!(!bench.is_dark());
    // The next flight has its own battery.
    bench.fly_at(0.0, 5.0);
    bench.clock_s = 1.0;
    bench.fly_at(24.0, 1.0);
    assert!(!bench.is_dark());
}

#[test]
fn an_aircraft_that_tells_of_no_voltage_keeps_its_avionics() {
    let mut bench = Bench::engaged();
    bench.sensed.engine.volts = None;
    bench.fly(2.0);
    assert!(bench.host.suite().afcs.is_engaged() && !bench.is_dark());
}

#[test]
fn a_flight_that_begins_on_the_ground_begins_with_the_alignment() {
    let mut bench = Bench::new();
    bench.sensed.on_ground = true;
    bench.fly(20.0);
    assert!(bench.host.suite().status.aligning);
    // A silence while it aligns brings no attitude.
    for _ in 0..40 {
        bench.hear(Heard::Nothing);
        assert!(bench.host.suite().sensed.attitude.is_none());
    }
    bench.fly(12.0);
    assert!(bench.host.suite().sensed.attitude.is_some());
    // The next flight begins in the air, where the power has long been on.
    bench.clock_s = 1.0;
    bench.sensed.on_ground = false;
    bench.fly(0.2);
    let suite = bench.host.suite();
    assert!(suite.sensed.attitude.is_some() && !suite.status.aligning);
}

/// Whether the autopilot flies soon after its key is pushed, `seconds` into a flight.
fn engages_after(bench: &mut Bench, seconds: f64) -> bool {
    bench.fly(seconds);
    bench.command(Command::Afcs(AfcsKey::Autopilot));
    bench.fly(1.0);
    bench.host.suite().afcs.is_engaged()
}

#[test]
fn an_aircraft_found_in_the_air_has_tested_its_servos_long_ago() {
    let mut bench = Bench::new();
    assert!(engages_after(&mut bench, 0.2), "the first flight");
    // The aircraft is put to the other end of the world.
    let gps = bench.sensed.gps.as_mut().unwrap();
    gps.at = LatLon::new(46.7, 8.0);
    bench.fly(0.2);
    assert!(
        !bench.host.suite().afcs.is_engaged(),
        "what it held is of the flight before"
    );
    assert!(engages_after(&mut bench, 0.2), "and the crew may engage it");
}

#[test]
fn servos_that_lose_their_power_in_the_air_test_themselves_again() {
    let mut bench = Bench::engaged();
    bench.fly_at(0.0, 20.0);
    bench.fly_at(24.0, 1.0);
    let status = |bench: &Bench| AutopilotStatus::from(&bench.host.suite().afcs.shown());
    assert_eq!(status(&bench), AutopilotStatus::Testing);
}
