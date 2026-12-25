//! The servos at the controls of a simple aircraft.

use sim3x_avionics::sensed::{Servos as Report, Yoke};
use sim3x_avionics::suite::afcs::{Commands, ServoCommands};

use super::Tree;
use crate::{Controls, Sensing, Servos, yoke};

pub(super) const DT_S: f64 = 0.02;

/// An aircraft whose controls work with the square of its speed, as FlightGear flies it.
pub(super) struct Aircraft {
    pub(super) tree: Tree,
    pub(super) servos: Servos,
    sensing: Sensing,
    /// Bank and pitch, degrees, and their rates.
    is: [f64; 2],
    rates: [f64; 2],
    pub(super) controls: Controls,
    ias_kt: f64,
    asked: ServoCommands,
    /// What the pilot's hand adds to the elevator against the servo.
    hand: f64,
}

impl Aircraft {
    pub(super) fn at(ias_kt: f64) -> Self {
        // The pilot holds the nose with the elevator, out of trim.
        let controls = Controls {
            aileron: 0.05,
            elevator: -0.2,
            trim: 0.0,
        };
        Self {
            tree: Tree::flying(),
            servos: Servos::default(),
            sensing: Sensing::default(),
            is: [0.0, 2.0],
            rates: [0.0, 0.0],
            controls,
            ias_kt,
            asked: ServoCommands::default(),
            hand: 0.0,
        }
    }

    pub(super) fn follow(&mut self, roll_deg: f64, pitch_deg: f64) {
        self.asked.follow = Some(Commands {
            roll_deg,
            pitch_deg,
        });
    }

    pub(super) fn fly(&mut self, seconds: f64) {
        for _ in 0..(seconds / DT_S) as usize {
            let Controls {
                aileron,
                elevator,
                trim,
            } = self.controls;
            for (path, value) in [
                ("/orientation/roll-deg", self.is[0]),
                ("/orientation/pitch-deg", self.is[1]),
                (
                    "/instrumentation/airspeed-indicator/indicated-speed-kt",
                    self.ias_kt,
                ),
                ("/controls/flight/aileron", aileron),
                ("/controls/flight/elevator", elevator),
                ("/controls/flight/elevator-trim", trim),
            ] {
                self.tree.set(path, value);
            }
            let record = self.tree.record();
            let held = yoke(&record);
            let report = self.servos.report(held);
            let sensed = self.sensing.sense(&record, report, 1.0, DT_S);
            let at = (&sensed, Controls::of(&record));
            if let Some(moved) = self.servos.drive(&self.asked, held, at, DT_S) {
                self.controls = read_back(&moved.line());
            }
            self.respond();
        }
    }

    /// A Cessna turns some 60 degrees a second with full aileron at 100 knots. It flies
    /// straight with a little of it held against the propeller, and level at 2 degrees with
    /// a fifth of the elevator or as much trim.
    fn respond(&mut self) {
        let pressure = (self.ias_kt / 100.0).powi(2);
        let roll = 60.0 * (self.controls.aileron - 0.05) * pressure;
        let elevator = self.controls.elevator + self.hand;
        let nose_up = -(elevator + 1.5 * self.controls.trim) - 0.2;
        let pitch = 30.0 * nose_up * pressure - 0.4 * (self.is[1] - 2.0);
        for ((is, rate), (to, lag_s)) in self
            .is
            .iter_mut()
            .zip(&mut self.rates)
            .zip([(roll, 0.15), (pitch, 0.3)])
        {
            *rate += (to - *rate) * DT_S / lag_s;
            *is += *rate * DT_S;
        }
    }
}

/// The controls as FlightGear takes them from the line.
fn read_back(line: &str) -> Controls {
    let words: Vec<f64> = line
        .trim_end()
        .split('\t')
        .map(|w| w.parse().unwrap())
        .collect();
    Controls {
        aileron: words[0],
        elevator: words[1],
        trim: words[2],
    }
}

#[test]
fn the_servos_fly_the_attitude_at_every_speed_and_trim_the_elevator_free() {
    for ias_kt in [60.0, 100.0, 150.0] {
        let mut aircraft = Aircraft::at(ias_kt);
        aircraft.follow(20.0, 5.0);
        let mut most = 0.0_f64;
        for _ in 0..80 {
            aircraft.fly(0.5);
            most = most.max(aircraft.is[0]);
        }
        let [roll, pitch] = aircraft.is;
        assert!((roll - 20.0).abs() < 0.3, "{ias_kt} kt: bank {roll}");
        assert!((pitch - 5.0).abs() < 0.3, "{ias_kt} kt: pitch {pitch}");
        assert!(most < 22.0, "{ias_kt} kt: went to {most}");
        let elevator = aircraft.controls.elevator;
        assert!(elevator.abs() < 0.07, "{ias_kt} kt: still holds {elevator}");
        assert!(aircraft.controls.trim < -0.05, "nose up");
    }
}

#[test]
fn engaging_takes_the_controls_over_where_they_are() {
    let mut aircraft = Aircraft::at(100.0);
    let pilot = aircraft.controls;
    aircraft.fly(1.0);
    assert_eq!(
        aircraft.controls, pilot,
        "nothing is sent while nobody asks"
    );
    let [roll, pitch] = aircraft.is;
    aircraft.follow(roll, pitch);
    aircraft.fly(DT_S);
    let moved = (aircraft.controls.elevator - pilot.elevator).abs();
    assert!(moved < 0.02, "the elevator jumped by {moved}");
}

#[test]
fn the_trim_switch_works_with_the_autopilot_off() {
    let mut aircraft = Aircraft::at(100.0);
    aircraft.tree.set("/sim3x/yoke/trim", 1);
    aircraft.fly(1.0);
    let Controls { elevator, trim, .. } = aircraft.controls;
    assert!(
        (trim + 0.06).abs() < 0.002,
        "nose up at the switch's speed: {trim}"
    );
    assert_eq!(elevator, -0.2);
    let held = yoke(&aircraft.tree.record());
    assert_eq!(
        held,
        Yoke {
            disconnect: false,
            trim: 1
        }
    );
    let report: Report = aircraft.servos.report(held);
    assert!(report.trim_switch && report.available);
}

#[test]
fn the_held_disconnect_button_takes_the_power_from_the_servos_and_the_trim() {
    let mut aircraft = Aircraft::at(100.0);
    aircraft.follow(20.0, 5.0);
    aircraft.fly(3.0);
    let running = aircraft.controls.trim;
    aircraft.fly(0.5);
    assert!(aircraft.controls.trim < running, "the motor runs");

    aircraft.tree.set("/sim3x/yoke/disconnect", 1);
    aircraft.tree.set("/sim3x/yoke/trim", 1);
    let stopped = aircraft.controls;
    aircraft.fly(2.0);
    assert_eq!(aircraft.controls, stopped, "the pilot has them all");

    // The avionics have let go meanwhile; the switch works again without the button.
    aircraft.asked = ServoCommands::default();
    aircraft.tree.set("/sim3x/yoke/disconnect", 0);
    aircraft.fly(0.5);
    assert!(aircraft.controls.trim < stopped.trim);
}

#[test]
fn a_failed_director_takes_the_trim_switch_with_it() {
    let mut aircraft = Aircraft::at(100.0);
    aircraft.asked.trim_dead = true;
    aircraft.tree.set("/sim3x/yoke/trim", 1);
    let before = aircraft.controls;
    aircraft.fly(1.0);
    assert_eq!(aircraft.controls, before, "the pilot has them all");
}

#[test]
fn a_hand_against_the_servo_runs_the_trim_away() {
    let mut aircraft = Aircraft::at(100.0);
    aircraft.follow(0.0, 2.0);
    aircraft.fly(40.0);
    let in_trim = aircraft.controls.trim;
    aircraft.fly(5.0);
    assert!((aircraft.controls.trim - in_trim).abs() < 0.01, "at rest");
    // The guide warns of it: a steady pull, and the motor trims against the pilot.
    aircraft.hand = -0.3;
    aircraft.fly(5.0);
    let after_five = aircraft.controls.trim;
    assert!(after_five > in_trim + 0.05, "nose down: {after_five}");
    aircraft.fly(5.0);
    assert!(aircraft.controls.trim > after_five + 0.03);
}
