//! What the pilot does at X-Plane's yoke in records that the host never works on.

use sim3x_avionics::suite::afcs::Lateral;

use super::*;

const PAUSED: &str = "sim/time/paused";

/// The numbers of the buttons: the disconnect, and the trim switch up and down.
const ONE_EACH: [f32; 3] = [1.0, 2.0, 4.0];

impl Together {
    /// X-Plane draws a frame and tells of it, with these buttons held, while the host is busy
    /// elsewhere.
    fn tell_unheard(&mut self, buttons: f32) {
        self.xplane.set(BUTTONS, buttons);
        self.xplane.fly(FRAME_S);
        self.now += Duration::from_secs_f64(FRAME_S);
        self.xplane.send();
    }
}

/// The plugin tells of a button for 0.3 seconds, and the host may be held up for longer.
#[test]
fn a_button_pressed_and_let_go_while_the_host_is_held_up_works() {
    for button in ONE_EACH {
        let mut together = Together::engaged();
        for told in [0.0, button, 0.0, 0.0] {
            together.tell_unheard(told);
        }
        together.fly(FRAME_S);
        assert!(!together.suite().afcs.is_engaged(), "{button} was lost");
        together.fly(FRAME_S);
        let servos = together.suite().sensed.servos;
        assert!(!servos.disconnect_held && !servos.trim_switch, "it sticks");
    }
}

#[test]
fn a_go_around_pressed_while_the_host_is_held_up_works_once() {
    let mut together = Together::engaged();
    for told in [0.0, 8.0, 0.0, 0.0] {
        together.tell_unheard(told);
    }
    together.fly(FRAME_S);
    assert_eq!(together.suite().afcs.lateral(), Some(Lateral::GoAround));
    together.press(Command::Afcs(AfcsKey::Heading));
    together.fly(1.0);
    assert_eq!(together.suite().afcs.lateral(), Some(Lateral::Heading));
}

#[test]
fn a_button_told_in_a_frame_without_time_works_with_the_next() {
    let mut together = Together::engaged();
    together.xplane.set(BUTTONS, 1.0);
    assert_eq!(together.turn(), Stepped::Alone);
    together.xplane.set(BUTTONS, 0.0);
    together.fly(FRAME_S);
    assert!(!together.suite().afcs.is_engaged());
}

#[test]
fn a_button_pressed_in_a_pause_does_nothing_after_it() {
    let mut together = Together::engaged();
    together.xplane.set(PAUSED, 1.0);
    for buttons in [0.0, 1.0, 0.0] {
        together.xplane.set(BUTTONS, buttons);
        assert_eq!(together.turn(), Stepped::Alone);
    }
    together.xplane.set(PAUSED, 0.0);
    together.fly(1.0);
    assert!(together.suite().afcs.is_engaged());
}
