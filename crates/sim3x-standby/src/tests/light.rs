//! The light of its screen: sec. 1.4.2.

use super::*;
use crate::{LightLevel, Window};

fn dim() -> Bench {
    let mut bench = Bench::on(true);
    bench.inputs.cockpit_light = Some(0.42);
    bench.wait(1.0);
    bench
}

#[test]
fn its_key_opens_what_sets_the_light_and_the_knob_sets_it() {
    let mut bench = dim();
    assert_eq!(bench.unit.light(), Some(0.42));
    bench.hold(STEP_S);
    assert_eq!(bench.view().window, Some(Window::Light));
    assert_eq!(bench.view().light, LightLevel::Auto);
    bench.turn(2);
    assert_eq!(bench.view().light, LightLevel::ByHand(50));
    bench.push();
    assert_eq!(bench.view().window, None);
    bench.inputs.cockpit_light = Some(0.9);
    bench.wait(STEP_S);
    assert_eq!(bench.unit.light(), Some(0.5), "it stays as it was set");
}

#[test]
fn its_key_pressed_again_leaves_the_light_to_the_cockpit() {
    let mut bench = dim();
    bench.hold(STEP_S);
    bench.turn(-3);
    assert_eq!(bench.unit.light(), Some(0.25));
    bench.hold(STEP_S);
    assert_eq!(bench.unit.light(), Some(0.42));
    assert_eq!(bench.view().window, Some(Window::Light));
    bench.push();
    // Opened again, it is as it was left.
    bench.hold(STEP_S);
    bench.turn(1);
    bench.push();
    bench.hold(STEP_S);
    assert_eq!(bench.view().light, LightLevel::ByHand(45));
}

/// Nobody could see how to set it again.
#[test]
fn it_cannot_be_set_to_no_light_at_all() {
    let mut bench = dim();
    bench.hold(STEP_S);
    bench.turn(i32::MIN);
    assert_eq!(bench.view().light, LightLevel::ByHand(5));
    bench.turn(i32::MAX);
    assert_eq!(bench.view().light, LightLevel::ByHand(100));
}

/// Table 1-1: the press that puts it on does no more than that.
#[test]
fn the_press_that_puts_it_on_opens_nothing() {
    let mut bench = Bench::on(false);
    bench.wait(1.0);
    bench.hold(STEP_S);
    assert_eq!(bench.view().window, None);
}
