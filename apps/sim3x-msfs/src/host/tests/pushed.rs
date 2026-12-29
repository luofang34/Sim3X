//! The pilot's hand on the yoke while envelope protection pushes against it.

use std::sync::atomic::AtomicBool;

use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::afcs::EnvelopePush;
use sim3x_panel::PanelLink;

use super::*;

/// Where the pilot of the stand-in holds the wings level.
const LEVEL: f64 = 0.05;
/// Where the pilot holds them to roll into the limit.
const HELD: f64 = LEVEL + 0.06;

fn trims(together: &Together) -> [f64; 2] {
    ["AILERON TRIM PCT", "ELEVATOR TRIM POSITION"].map(|name| together.is(name))
}

fn yoke(together: &Together) -> [f64; 2] {
    ["AILERON POSITION", "ELEVATOR POSITION"].map(|name| together.is(name))
}

fn hold_ailerons(together: &mut Together, at: f64) {
    let variables = &mut together.msfs.variables;
    variables.insert("AILERON POSITION".to_owned(), at);
}

/// The pilot rolls into the limit of 45 degrees with a little aileron and goes on holding it, by
/// which the aircraft would soon lie on its side. The push goes on until the bank is 30, and
/// comes to rest between the two, where it is as strong as the hand.
fn pushed() -> Together {
    let mut together = Together::new();
    together.fly(10.0);
    assert!(together.host.suite().afcs.shown().protection.watches);
    hold_ailerons(&mut together, HELD);
    let mut most = 0.0_f64;
    for _ in 0..900 {
        together.frame();
        most = most.max(together.msfs.aircraft.roll_deg);
    }
    assert!(most > 45.0 && most < 52.0, "{most}");
    let bank = together.msfs.aircraft.roll_deg;
    assert!((30.0..45.0).contains(&bank), "{bank}");
    let [aileron, elevator] = trims(&together);
    assert!(aileron < -0.05 && elevator == 0.0, "{aileron} {elevator}");
    assert_eq!(yoke(&together), [HELD, 0.2], "the hand is left alone");
    together
}

/// Takes orders until the push is off the trims.
fn is_taken_back(together: &mut Together) {
    together.attend_until(|msfs| {
        msfs.variables["AILERON TRIM PCT"] == 0.0 && msfs.variables["ELEVATOR TRIM POSITION"] == 0.0
    });
}

#[test]
fn a_push_reaches_the_aircraft_and_ends_when_the_hand_gives_way() {
    let mut together = pushed();
    hold_ailerons(&mut together, LEVEL);
    together.fly(10.0);
    let bank = together.msfs.aircraft.roll_deg;
    assert!(bank < 30.5, "{bank}");
    assert_eq!(trims(&together), [0.0; 2]);
    let set = together.msfs.set;
    together.fly(1.0);
    assert_eq!(together.msfs.set, set, "the pilot has them alone");
    assert_eq!(yoke(&together), [LEVEL, 0.2]);
}

#[test]
fn a_push_is_taken_back_in_the_frame_in_which_the_pilot_disconnects() {
    let mut together = pushed();
    together.act(&[CrewAction::Hold(Yoke {
        disconnect: true,
        trim: 0,
    })]);
    together.frame();
    is_taken_back(&mut together);
}

/// The simulator tells of a pause as it begins, and may send nothing until it ends.
#[test]
fn a_push_is_taken_back_in_a_pause_and_goes_on_after_it() {
    let mut together = pushed();
    together.msfs.pause(true);
    together.wait(1.0);
    is_taken_back(&mut together);
    together.msfs.pause(false);
    together.fly(1.0);
    assert!(trims(&together)[0] < -0.05);
    assert_eq!(yoke(&together), [HELD, 0.2]);
}

#[test]
fn a_push_is_taken_back_when_the_simulator_is_silent_and_when_it_is_heard_again() {
    let mut together = pushed();
    together.keep_silent_until(|suite| suite.sensed.attitude.is_none());
    is_taken_back(&mut together);
    hold_ailerons(&mut together, LEVEL);
    together.frame();
    assert!(trims(&together)[0] <= 0.0, "nothing is taken back twice");
}

/// Only the panel has the button that ends a push, and shows why there is one.
#[test]
fn a_push_is_taken_back_when_the_last_display_leaves() {
    let mut together = pushed();
    // The device goes on listening to somebody else.
    let other = PanelLink::listen("127.0.0.1:0".parse().unwrap(), "another", &[]).unwrap();
    together.station = calling(other.address());
    let began = Instant::now();
    while trims(&together)[0] != 0.0 {
        assert!(began.elapsed() < PATIENCE, "it pushes on");
        together.frame();
        std::thread::sleep(Duration::from_millis(20));
    }
    let push = together.host.suite().afcs.shown().protection.push;
    assert_ne!(push, EnvelopePush::default());
}

/// Else the aircraft would fly on out of trim, with nobody there who knows of it.
#[test]
fn a_host_that_is_told_to_stop_takes_its_push_back() {
    let Together { host, mut msfs, .. } = pushed();
    host.run_blocking(&AtomicBool::new(true)).unwrap();
    msfs.attend();
    assert_eq!(msfs.variables["AILERON TRIM PCT"], 0.0);
    assert_eq!(msfs.variables["ELEVATOR TRIM POSITION"], 0.0);
    assert_eq!(msfs.variables["AILERON POSITION"], HELD);
}

/// The avionics begin anew over another connection, and the simulator has kept the push.
#[test]
fn a_push_is_taken_back_after_the_connection_was_lost() {
    let mut together = pushed();
    together.msfs.cut_off();
    together.now += Duration::from_secs(3);
    together.connect();
    let began = Instant::now();
    while trims(&together)[0] != 0.0 {
        assert!(began.elapsed() < PATIENCE, "it stays on the trims");
        together.msfs.fly(FRAME_S);
        together.now += Duration::from_secs_f64(FRAME_S);
        let stepped = together.host.step_blocking(together.now).unwrap();
        assert_eq!(stepped, Stepped::Alone, "the avionics wait for it");
        together.msfs.attend();
    }
    together.fly(0.2);
    assert_eq!(trims(&together), [0.0; 2]);
    assert_eq!(yoke(&together), [HELD, 0.2]);
}

/// Another aircraft is trimmed as it is.
#[test]
fn a_push_is_not_taken_back_from_another_aircraft() {
    let mut together = pushed();
    together.msfs.start_again(false);
    let trim = "ELEVATOR TRIM POSITION".to_owned();
    together.msfs.variables.insert(trim, 4.0);
    together.now += Duration::from_secs(3);
    together.connect();
    together.fly(0.2);
    assert_eq!(trims(&together), [0.0, 4.0]);
    assert_eq!(together.msfs.set, 0);
}

/// Nobody takes back the push of a host that is killed. It is no more than a hand can hold.
#[test]
fn a_host_that_is_killed_leaves_no_more_than_the_limit() {
    let mut together = Together::new();
    together.fly(10.0);
    hold_ailerons(&mut together, 0.95);
    let mut most = 0.0_f64;
    // Beyond 75 degrees the servos do not work, and the avionics end the push themselves.
    for _ in 0..75 {
        if together.msfs.aircraft.roll_deg > 65.0 {
            break;
        }
        together.frame();
        most = most.max(-trims(&together)[0]);
    }
    let bank = together.msfs.aircraft.roll_deg;
    assert!((65.0..70.0).contains(&bank), "far past the limit: {bank}");
    assert!((most - 0.1).abs() < 1e-9, "{most}");
    let Together { host, mut msfs, .. } = together;
    drop(host);
    msfs.attend();
    let left = msfs.variables["AILERON TRIM PCT"];
    assert!((left + 0.1).abs() < 1e-9, "{left}");
}

/// Servos without power hold nothing.
#[test]
fn a_push_ends_with_the_electrical_power() {
    let mut together = pushed();
    let variables = &mut together.msfs.variables;
    variables.insert("ELECTRICAL BUS VOLTAGE:1".to_owned(), 0.0);
    together.fly(0.4);
    is_taken_back(&mut together);
    assert_eq!(yoke(&together), [HELD, 0.2]);
}

/// The simulator moves the elevator trim by the switch on its yoke, and the push would undo that.
#[test]
fn a_pilot_who_trims_during_a_push_keeps_that_trim_after_it() {
    let mut together = pushed();
    for _ in 0..50 {
        together.msfs.press("ELEV_TRIM_UP");
        together.frame();
    }
    together.fly(1.0);
    let [aileron, trimmed_deg] = trims(&together);
    assert!(aileron < -0.05, "it still pushes: {aileron}");
    assert!(trimmed_deg > 0.2, "{trimmed_deg}");
    hold_ailerons(&mut together, LEVEL);
    together.fly(10.0);
    let [aileron, left_deg] = trims(&together);
    assert!(aileron.abs() < 0.001, "{aileron}");
    assert!(
        (left_deg - trimmed_deg).abs() < 0.1,
        "{left_deg} of {trimmed_deg}"
    );
}
