//! The pilot's hand on the yoke while envelope protection pushes against it.

use std::sync::atomic::AtomicBool;

use sim3x_avionics::suite::afcs::EnvelopePush;
use sim3x_panel::PanelLink;

use super::*;

/// The pilot rolls into the limit of 45 degrees with a little aileron and goes on holding it, by
/// which the aircraft would soon lie on its side. The push goes on until the bank is 30, and
/// comes to rest between the two, where it is as strong as the hand.
fn pushed() -> Together {
    let mut together = Together::new();
    together.listen();
    together.fly(TEST_S);
    assert!(together.suite().afcs.shown().protection.watches);
    together.xplane.hand = 0.15;
    let mut most = 0.0_f64;
    for _ in 0..375 {
        together.fly(FRAME_S);
        most = most.max(together.xplane.roll_deg);
    }
    assert!(most > 45.0 && most < 52.0, "{most}");
    let bank = together.xplane.roll_deg;
    assert!((30.0..45.0).contains(&bank), "{bank}");
    let [on, roll, _] = together.servos();
    assert!(on == 1.0 && roll < -0.05, "{on} {roll}");
    together
}

#[test]
fn a_push_reaches_the_aircraft_and_ends_when_the_hand_gives_way() {
    let mut together = pushed();
    together.xplane.hand = 0.0;
    together.fly(10.0);
    let bank = together.xplane.roll_deg;
    assert!(bank < 30.5, "{bank}");
    assert_eq!(together.servos(), [0.0; 3], "the pilot has them alone");
}

#[test]
fn a_push_lets_go_in_the_frame_in_which_the_pilot_disconnects() {
    let mut together = pushed();
    together.disconnect();
    assert_eq!(together.servos(), [0.0; 3]);
}

#[test]
fn a_push_lets_go_in_a_pause() {
    let mut together = pushed();
    together.xplane.set("sim/time/paused", 1.0);
    let began = Instant::now();
    while together.servos() != [0.0; 3] {
        assert!(began.elapsed() < PATIENCE);
        assert_eq!(together.turn(), Stepped::Alone);
    }
}

/// Only the panel has the button that ends a push, and shows why there is one.
#[test]
fn a_push_lets_go_when_the_last_display_leaves_and_comes_back_with_it() {
    let mut together = pushed();
    // The device goes on listening to somebody else.
    let other = PanelLink::listen("127.0.0.1:0".parse().unwrap(), "another", &[]).unwrap();
    together.station = calling(other.address());
    let began = Instant::now();
    while together.servos() != [0.0; 3] {
        assert!(began.elapsed() < PATIENCE, "it pushes on");
        together.fly(FRAME_S);
        std::thread::sleep(Duration::from_millis(20));
    }
    // The wings stay as they are while nobody pushes.
    together.xplane.hand = 0.0;
    let push = together.suite().afcs.shown().protection.push;
    assert_ne!(push, EnvelopePush::default());
    together.call_again();
    let began = Instant::now();
    while together.servos()[0] == 0.0 {
        assert!(began.elapsed() < PATIENCE, "it never pushes again");
        together.fly(FRAME_S);
    }
}

#[test]
fn a_host_that_is_told_to_stop_takes_its_push_off() {
    let mut together = pushed();
    let host = together.host.take().unwrap();
    let running = std::thread::spawn(move || host.run_blocking(&AtomicBool::new(true)));
    let began = Instant::now();
    while !running.is_finished() {
        assert!(began.elapsed() < PATIENCE, "it never ends");
        together.xplane.take();
        together.xplane.fly(0.01);
        together.xplane.send();
        std::thread::sleep(Duration::from_millis(10));
    }
    running.join().unwrap().unwrap();
    together.xplane.take();
    assert_eq!(together.servos(), [0.0; 3]);
}

/// Servos without power hold nothing.
#[test]
fn a_push_ends_with_the_electrical_power() {
    let mut together = pushed();
    together.xplane.volts = [0.0; 2];
    together.fly(FRAME_S);
    assert_eq!(together.servos(), [0.0; 3]);
}
