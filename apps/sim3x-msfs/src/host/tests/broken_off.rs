//! Flights that are interrupted.

use std::sync::atomic::Ordering;

use sim3x_avionics::command::Select;

use super::*;

/// A display is shown the avionics 25 times in this, if at all.
const HIDDEN: Duration = Duration::from_secs(1);

#[test]
fn frames_that_stop_flag_the_instruments_and_those_that_come_back_clear_them() {
    let mut together = Together::with_the_autopilot();
    together.wait(0.75);
    let late = together.shown();
    let has_attitude = late.sensed.attitude.is_some();
    assert!(has_attitude && late.afcs.is_engaged(), "a hitch");
    together.keep_silent_until(|suite| suite.sensed.attitude.is_none());
    together.wait(2.0);
    let failed = together.shown();
    assert!(failed.sensed.attitude.is_none() && failed.sensed.gps.is_none());
    assert!(!failed.afcs.is_engaged());
    together.attend_until(|msfs| msfs.variables["AILERON POSITION"] == 0.0);
    together.fly(0.2);
    let back = together.shown();
    assert!(back.sensed.attitude.is_some() && back.sensed.gps.is_some());
    assert!(!back.afcs.is_engaged(), "only the pilot engages it");
}

/// The simulator tells of a pause as it begins, and may send nothing until it ends.
#[test]
fn a_pause_of_any_length_changes_nothing() {
    let mut together = Together::with_the_autopilot();
    together.read_card();
    let before = together.shown();
    together.msfs.pause(true);
    together.wait(30.0);
    assert_eq!(together.shown(), before);
    together.attend_until(|msfs| msfs.variables["AILERON POSITION"] == 0.0);
    together.press(Command::Select(Select::Heading(200.0)));
    let selected = together.host.suite().selections.heading_deg;
    assert_eq!(selected, 200.0, "the crew can work the panel");
    together.msfs.pause(false);
    assert_eq!(together.frame(), Stepped::Moved, "it goes on where it was");
    together.fly(2.0);
    assert!(together.host.suite().afcs.is_engaged());
    assert_ne!(together.is("AILERON POSITION"), 0.0, "the servos fly on");
}

/// Another simulator drew no frame for 2.3 seconds on a busy computer, and its clock stood
/// still. Nothing has failed then.
#[test]
fn a_simulator_that_stutters_does_not_cost_the_autopilot() {
    let mut together = Together::with_the_autopilot();
    together.wait(2.3);
    assert!(together.host.suite().sensed.attitude.is_some());
    together.fly(2.0);
    assert!(together.host.suite().afcs.is_engaged());
    assert_ne!(together.is("AILERON POSITION"), 0.0, "the servos fly on");
}

/// Another simulator drew no frame for 6.2 seconds as its weather was changed in flight.
#[test]
fn a_simulator_that_loads_does_not_cost_the_autopilot() {
    let mut together = Together::with_the_autopilot();
    together.wait(6.25);
    assert!(together.host.suite().sensed.attitude.is_some());
    together.fly(2.0);
    assert!(together.host.suite().afcs.is_engaged());
    assert_ne!(together.is("AILERON POSITION"), 0.0, "the servos fly on");
}

/// A display that is shown nothing says that the simulator does not answer, after a second and
/// a half. A pause of the simulator is no silence.
#[test]
fn a_simulator_that_loads_for_long_is_said_not_to_answer_until_it_does() {
    let mut together = Together::with_the_autopilot();
    let trim = together.is("ELEVATOR TRIM POSITION");
    together.wait(3.5);
    assert!(
        together.is_shown_within(PATIENCE),
        "a stutter hides nothing"
    );
    let before = together.host.suite().clone();
    for seconds in [1.0, 1.5] {
        together.wait(seconds);
        assert!(!together.is_shown_within(HIDDEN), "it still looks alive");
    }
    let after = together.host.suite();
    assert_eq!((&after.afcs, &after.sensed), (&before.afcs, &before.sensed));
    assert_eq!(together.is("ELEVATOR TRIM POSITION"), trim);
    together.frame();
    assert!(together.is_shown_within(PATIENCE), "it answers again");
    assert!(together.host.suite().afcs.is_engaged());
    together.msfs.pause(true);
    together.wait(10.0);
    assert!(together.is_shown_within(PATIENCE), "a pause");
}

#[test]
fn a_simulator_that_is_closed_while_it_loads_is_not_waited_for() {
    let mut together = Together::with_the_autopilot();
    together.wait(3.0);
    assert!(together.host.suite().sensed.attitude.is_some());
    together.msfs.cut_off();
    together.wait(1.5);
    assert!(together.host.suite().sensed.attitude.is_none());
    assert!(!together.host.suite().afcs.is_engaged());
}

/// Its frames get lost, and its clock goes on.
#[test]
fn a_simulator_that_flies_on_without_frames_is_not_waited_for_as_long() {
    let mut together = Together::with_the_autopilot();
    let now = together.now;
    together.msfs.tell_time_after(3.0);
    together.keep_silent_until(|suite| suite.sensed.attitude.is_none());
    let silent = together.now - now;
    assert!(silent > Duration::from_secs(5) && silent < Duration::from_secs(7));
}

/// While the simulator draws no frame it still answers what is asked once a second. That cost
/// the autopilot in a flight: the frames stopped for 1.15 seconds.
#[test]
fn a_stutter_with_other_answers_in_it_does_not_cost_the_autopilot() {
    let mut together = Together::with_the_autopilot();
    for _ in 0..4 {
        together.wait(0.5);
        together.msfs.system_event("Sim", 1);
    }
    assert!(together.host.suite().sensed.attitude.is_some());
    together.fly(2.0);
    assert!(together.host.suite().afcs.is_engaged());
}

/// Beside another simulator on a busy computer, frames came up to 0.6 seconds late, many times
/// in a flight.
#[test]
fn the_servos_keep_the_controls_through_a_late_frame() {
    let mut together = Together::with_the_autopilot();
    together.frame();
    for _ in 0..6 {
        together.now += Duration::from_millis(100);
        together.host.step_blocking(together.now).unwrap();
        together.msfs.attend();
        // Controls that were handed back would stay in the middle, as no frame moves them.
        assert_ne!(together.is("AILERON POSITION"), 0.0);
    }
}

#[test]
fn a_simulator_that_hangs_is_told_from_one_that_stutters() {
    let mut together = Together::with_the_autopilot();
    let now = together.now;
    together.keep_silent_until(|suite| suite.sensed.attitude.is_none());
    assert!(together.now - now > Duration::from_secs(20));
    assert!(!together.host.suite().afcs.is_engaged());
}

/// In the menus the frames go on, of an aircraft that nobody flies. The simulator tells that
/// it runs, with a pause of its own kind and the clock standing still.
#[test]
fn the_menus_have_no_aircraft() {
    let mut together = Together::with_the_autopilot();
    together.msfs.system_event("Sim", 0);
    together.msfs.aircraft.camera = 32.0;
    together.msfs.system_event("Sim", 1);
    together.msfs.system_event("Pause_EX1", 8);
    for _ in 0..12 {
        together.msfs.fly(0.0);
        together.wait(0.25);
    }
    assert!(together.shown().sensed.attitude.is_none());
    together.msfs.aircraft.camera = 2.0;
    together.msfs.system_event("Pause_EX1", 0);
    together.msfs.aircraft.clock_s = 1.0;
    together.fly(0.2);
    let shown = together.shown();
    assert!(shown.sensed.attitude.is_some());
    // In the air the power has been on for half a minute.
    let begun_s = shown.sensed.uptime_s - 30.0;
    assert!((0.0..0.5).contains(&begun_s), "{begun_s}");
}

/// The menu over a flight has cameras of the menus too, and the frames of the flight go on in it.
/// That cost the autopilot in a session.
#[test]
fn the_menu_over_a_flight_changes_nothing() {
    let mut together = Together::with_the_autopilot();
    together.read_card();
    let before = together.shown();
    together.msfs.system_event("Pause_EX1", 8);
    for camera in [29.0, 34.0] {
        together.msfs.aircraft.camera = camera;
        for _ in 0..20 {
            together.msfs.fly(0.0);
            together.wait(0.25);
        }
    }
    assert_eq!(together.shown(), before);
    together.msfs.system_event("Pause_EX1", 0);
    together.msfs.aircraft.camera = 2.0;
    together.fly(2.0);
    assert!(together.host.suite().afcs.is_engaged());
    assert_ne!(together.is("AILERON POSITION"), 0.0, "the servos fly on");
}

#[test]
fn a_simulator_started_again_is_found_again() {
    for orderly in [true, false] {
        let mut together = Together::with_the_autopilot();
        let place = together.msfs.address();
        together.msfs.start_again(orderly);
        assert_eq!(together.msfs.address(), place);
        together.now += Duration::from_secs(3);
        together.connect();
        let shown = together.shown();
        assert!(shown.sensed.attitude.is_none() && !shown.afcs.is_engaged());
        together.fly(0.2);
        let shown = together.shown();
        assert!(shown.sensed.attitude.is_some() && !shown.afcs.is_engaged());
        assert_eq!(together.msfs.set, 0, "it has a new pilot");
    }
}

/// The program ends with the autopilot engaged and frames unread.
#[test]
fn a_host_that_is_stopped_lets_go_of_the_controls() {
    let mut together = Together::with_the_autopilot();
    assert_ne!(together.is("AILERON POSITION"), 0.0);
    for _ in 0..50 {
        together.msfs.send();
    }
    let stop = AtomicBool::new(false);
    stop.store(true, Ordering::SeqCst);
    together.host.run_blocking(&stop).unwrap();
    let began = Instant::now();
    while together.msfs.variables["AILERON POSITION"] != 0.0 {
        assert!(began.elapsed() < PATIENCE, "the controls are still held");
        together.msfs.attend();
    }
}

#[test]
fn an_aircraft_without_power_is_left_to_its_pilot() {
    let mut together = Together::with_the_autopilot();
    let volts = "ELECTRICAL BUS VOLTAGE:1".to_owned();
    together.msfs.variables.insert(volts.clone(), 0.0);
    together.fly(FRAME_S);
    let began = Instant::now();
    while together.msfs.variables["AILERON POSITION"] != 0.0 {
        assert!(began.elapsed() < PATIENCE, "the controls are still held");
        together.msfs.attend();
    }
    together.fly(1.0);
    let dark = together.shown();
    assert!(!dark.status.display.is_on() && !dark.afcs.is_engaged());
    together.msfs.variables.insert(volts, 24.0);
    together.fly(1.0);
    let back = together.shown();
    assert!(back.status.display.is_on() && !back.afcs.is_engaged());
    assert!(back.status.aligning);
}
