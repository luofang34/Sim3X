//! The avionics on records that come one by one.

use std::path::Path;

use sim3x_avionics::command::{RadioCommand, Select, TunerId};
use sim3x_avionics::demo::World;
use sim3x_avionics::sensed::failures::Failure;
use sim3x_avionics::suite::afcs::AfcsKey;

use super::*;
use crate::stand_in::{Aircraft, Protocol, Tree};

const FRAME_S: f64 = 0.04;

/// The avionics in the stand-in's aircraft, without anything between them.
struct Bench {
    deck: Deck,
    aircraft: Aircraft,
    tree: Tree,
    out: Protocol,
    now: Instant,
}

impl Bench {
    fn new() -> Self {
        Self::failing(&[])
    }

    fn failing(fails: &[PlannedFailure]) -> Self {
        let adapter = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters");
        let aircraft = Aircraft::default();
        let now = Instant::now();
        Self {
            deck: Deck::new(None, Box::new(World::default()), fails, now),
            tree: aircraft.tree(),
            aircraft,
            out: Protocol::read(&adapter.join("sim3x-flightgear/flightgear"), "sim3x-out"),
            now,
        }
    }

    /// In the air with the autopilot on and a frequency tuned.
    fn cruising() -> Self {
        let mut bench = Self::new();
        bench.fly(10.0);
        for command in [
            Command::Afcs(AfcsKey::Autopilot),
            Command::Select(Select::Heading(90.0)),
            Command::Radio(RadioCommand::Active(TunerId::Com(0), 124_350)),
        ] {
            bench.deck.work(CrewAction::Command(command));
        }
        assert!(bench.fly(1.0).is_some() && bench.suite().afcs.engaged);
        bench
    }

    fn suite(&self) -> &Suite {
        self.deck.suite()
    }

    fn record(&self) -> Record {
        Record::read(self.out.line(&self.tree).as_bytes()).unwrap()
    }

    /// Has the avionics hear a record of the aircraft as it is, `after_s` later.
    fn hear(&mut self, after_s: f64) -> Option<Controls> {
        self.now += Duration::from_secs_f64(after_s);
        self.aircraft.show(&mut self.tree);
        self.deck.hear(&self.record(), self.now)
    }

    fn fly(&mut self, seconds: f64) -> Option<Controls> {
        let mut moved = None;
        for _ in 0..(seconds / FRAME_S).round() as u32 {
            self.aircraft.fly(&self.tree, FRAME_S);
            moved = self.hear(FRAME_S);
        }
        moved
    }

    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.02).round() as u32 {
            self.now += Duration::from_millis(20);
            self.deck.go_on(self.now);
        }
    }

    /// The avionics have been switched on again, and remember.
    fn is_new_flight(&self) -> bool {
        let suite = self.suite();
        assert_eq!(suite.radios.com[0].active_khz, 124_350);
        suite.sensed.uptime_s < 1.0 && !suite.afcs.engaged
    }
}

#[test]
fn before_flightgear_speaks_every_sensor_has_failed() {
    let mut bench = Bench::new();
    bench.wait(3.0);
    let sensed = &bench.suite().sensed;
    assert!(sensed.air.is_none() && sensed.attitude.is_none() && sensed.gps.is_none());
    assert!((sensed.uptime_s - 3.0).abs() < 1e-6);
    bench.fly(1.0);
    let suite = bench.suite();
    assert!((suite.sensed.uptime_s - 4.0).abs() < 0.05, "they stay on");
    assert!((suite.flight.altitude_ft.unwrap() - 3_000.0).abs() < 30.0);
}

#[test]
fn what_is_planned_to_fail_does_so_on_every_flight() {
    let adahrs = PlannedFailure {
        failure: Failure::Adahrs,
        after_s: 5.0,
    };
    let mut bench = Bench::failing(&[adahrs]);
    bench.fly(4.0);
    let works = |bench: &Bench| {
        let sensed = &bench.suite().sensed;
        assert_eq!(sensed.air.is_some(), sensed.attitude.is_some());
        sensed.air.is_some()
    };
    assert!(works(&bench));
    bench.fly(2.0);
    assert!(!works(&bench));
    assert!(
        bench.suite().sensed.gps.is_some(),
        "nothing else has failed"
    );
    bench.wait(1.5);
    assert!(!works(&bench), "nor does it work while no record comes");
    bench.aircraft.clock_s = 2.0;
    bench.fly(1.0);
    assert!(works(&bench), "another flight, another unit");
    bench.fly(5.0);
    assert!(!works(&bench));
}

#[test]
fn a_late_record_changes_nothing() {
    let mut bench = Bench::cruising();
    let before = bench.suite().clone();
    let clock_s = bench.aircraft.clock_s;
    bench.aircraft.clock_s -= 0.5;
    bench.aircraft.altitude_ft -= 200.0;
    assert_eq!(bench.hear(0.01), None);
    assert_eq!(*bench.suite(), before);
    bench.aircraft.altitude_ft += 200.0;
    bench.aircraft.clock_s = clock_s + FRAME_S;
    assert!(
        bench.hear(0.01).is_some(),
        "the next one in order is of use"
    );
}

#[test]
fn a_clock_that_starts_again_switches_the_avionics_off_and_on() {
    let mut bench = Bench::cruising();
    bench.aircraft.clock_s = 2.0;
    assert_eq!(bench.hear(FRAME_S), None);
    assert!(bench.suite().afcs.engaged, "one record is no proof");
    assert_eq!(bench.fly(0.4), None, "nobody has engaged the autopilot");
    assert!(bench.is_new_flight());
}

#[test]
fn an_aircraft_put_elsewhere_has_its_avionics_switched_off_and_on() {
    let mut bench = Bench::cruising();
    bench.aircraft.latitude_deg -= 1.0;
    bench.aircraft.altitude_ft = 200.0;
    assert_eq!(bench.fly(FRAME_S), None);
    assert!(bench.is_new_flight());
    let air = bench.suite().sensed.air.unwrap();
    assert!(air.vs_fpm.abs() < 100.0, "nobody fell: {}", air.vs_fpm);
}

#[test]
fn another_time_of_day_is_shown_and_no_more() {
    let mut bench = Bench::cruising();
    let before = bench.suite().clone();
    bench.aircraft.fly(&bench.tree, FRAME_S);
    bench.aircraft.show(&mut bench.tree);
    bench.tree.set("/sim/time/gmt", "2026-12-24T03:04:05");
    bench.now += Duration::from_secs_f64(FRAME_S);
    let record = bench.record();
    assert!(bench.deck.hear(&record, bench.now).is_some());
    let suite = bench.suite();
    assert!(suite.sensed.utc_s.unwrap() > before.sensed.utc_s.unwrap() + 86_400.0);
    assert!(suite.afcs.engaged);
    assert!((suite.sensed.uptime_s - before.sensed.uptime_s - FRAME_S).abs() < 1e-6);
}

#[test]
fn a_clock_put_forward_is_not_an_hour_of_flight() {
    let mut bench = Bench::cruising();
    let before = bench.suite().clone();
    let trim = |tree: &Tree| tree.number("/controls/flight/elevator-trim").unwrap();
    // The elevator is held up, so that the trim motor runs.
    assert!(before.sensed.servos.pitch_effort.abs() > 0.1);
    bench.aircraft.clock_s += 3_600.0;
    let moved = bench.hear(FRAME_S).unwrap();
    assert!((moved.trim - trim(&bench.tree)).abs() < 0.05, "{moved:?}");
    let suite = bench.suite();
    assert!(suite.afcs.engaged && suite.sensed.attitude.is_some());
    assert!(suite.sensed.uptime_s - before.sensed.uptime_s <= 1.0);
    assert!(suite.timers.flight_s - before.timers.flight_s <= 1.0);
}

#[test]
fn a_hitch_is_waited_for() {
    let mut bench = Bench::cruising();
    let before = bench.suite().clone();
    bench.wait(0.9);
    assert_eq!(*bench.suite(), before);
    for _ in 0..9 {
        bench.aircraft.fly(&bench.tree, 0.1);
    }
    assert!(bench.hear(0.01).is_some());
    let suite = bench.suite();
    assert!(suite.afcs.engaged);
    assert!((suite.sensed.uptime_s - before.sensed.uptime_s - 0.9).abs() < 1e-6);
}

#[test]
fn time_that_went_by_in_silence_is_not_lived_through_twice() {
    let mut bench = Bench::cruising();
    let uptime_s = bench.suite().sensed.uptime_s;
    bench.wait(8.0);
    let silent = &bench.suite().sensed;
    assert!((silent.uptime_s - uptime_s - 8.0).abs() < 1e-6);
    // The records were lost, and the aircraft flew on.
    for _ in 0..200 {
        bench.aircraft.fly(&bench.tree, FRAME_S);
    }
    assert_eq!(bench.fly(FRAME_S), None);
    let suite = bench.suite();
    assert!((suite.sensed.uptime_s - uptime_s - 8.0 - FRAME_S).abs() < 1e-6);
    assert!(suite.sensed.attitude.is_some() && !suite.afcs.engaged);
}

#[test]
fn a_pause_that_is_over_the_moment_records_return_is_seen_at_once() {
    let mut bench = Bench::cruising();
    bench.wait(5.0);
    assert!(bench.suite().sensed.gps.is_none());
    assert_eq!(bench.hear(0.01), None, "the clock stands where it stood");
    assert!(bench.suite().sensed.gps.is_some() && bench.suite().sensed.attitude.is_some());
}

#[test]
fn a_record_without_a_clock_is_none() {
    let mut bench = Bench::cruising();
    bench.tree.set("/sim/time/elapsed-sec", "");
    let record = bench.record();
    for _ in 0..100 {
        bench.now += Duration::from_millis(20);
        assert_eq!(bench.deck.hear(&record, bench.now), None);
        bench.deck.go_on(bench.now);
    }
    assert!(bench.suite().sensed.attitude.is_none());
}

#[test]
fn a_sensor_that_fails_in_flightgear_fails_alone() {
    let mut bench = Bench::cruising();
    bench.aircraft.fly(&bench.tree, FRAME_S);
    bench.aircraft.show(&mut bench.tree);
    let altitude = "/instrumentation/altimeter/pressure-alt-ft";
    bench.tree.set(altitude, "");
    bench.now += Duration::from_secs_f64(FRAME_S);
    let record = bench.record();
    assert_eq!(bench.deck.hear(&record, bench.now), None, "it lets go");
    let suite = bench.suite();
    assert!(suite.sensed.air.is_none() && !suite.afcs.engaged);
    assert!(suite.sensed.attitude.is_some() && suite.sensed.gps.is_some());
}

#[test]
fn the_buttons_of_both_yokes_work() {
    let mut bench = Bench::cruising();
    bench.tree.set("/sim3x/yoke/disconnect", 1);
    assert_eq!(bench.fly(FRAME_S), None);
    assert!(!bench.suite().afcs.engaged, "the joystick's");
    bench.tree.set("/sim3x/yoke/disconnect", 0);
    let nose_down = Yoke {
        disconnect: false,
        trim: -1,
    };
    bench.deck.work(CrewAction::Hold(nose_down));
    let trimmed = bench.fly(FRAME_S).unwrap();
    assert!(trimmed.trim > 0.0, "the panel's: {trimmed:?}");
    bench.deck.work(CrewAction::Hold(Yoke::default()));
    assert_eq!(bench.fly(FRAME_S), None);
}

#[test]
fn a_new_fuel_computer_is_told_what_is_in_the_tanks() {
    let mut bench = Bench::new();
    bench.fly(1.0);
    let engine = &bench.suite().engine;
    assert!(engine.fuel_set);
    assert!((engine.fuel_remaining().unwrap() - 37.5).abs() < 0.1);
}
