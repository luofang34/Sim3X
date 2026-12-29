//! The screen of the second radio in the light of the cockpit.

use super::*;

/// It is lit as the display beside it is, and moved by what its crew has chosen.
#[test]
fn its_screen_follows_the_light_in_the_cockpit() {
    let mut bench = Bench::new();
    bench.wait(8.0);
    let light = |bench: &Bench| bench.stack.second_radio().unwrap().light();
    bench.readings.cockpit_lux = None;
    bench.step();
    assert_eq!(light(&bench), None);
    bench.readings.cockpit_lux = Some(20_000.0);
    bench.step();
    let by_day = light(&bench).unwrap();
    bench.readings.cockpit_lux = Some(5.0);
    bench.step();
    let by_night = light(&bench).unwrap();
    assert!(by_night < by_day);
    for action in [
        Action::Down(Key::Menu),
        Action::Up(Key::Menu),
        Action::Outer(2),
        Action::Inner(1),
        Action::Down(Key::DoubleKnob),
        Action::Up(Key::DoubleKnob),
        Action::Inner(10),
    ] {
        bench.work(action);
    }
    bench.step();
    assert!((light(&bench).unwrap() - by_night - 0.1).abs() < 1e-6);
}
