//! The standby display beside the others.

use std::vec::Vec;

use sim3x_avionics::sensed::failures::NavigatorFailure;
use sim3x_standby::{Message, StandbyDisplay};

use super::*;

impl Bench {
    fn standby(&self) -> &StandbyDisplay {
        self.stack.standby().unwrap()
    }

    fn messages(&self) -> Vec<Message> {
        let view = self.standby().view().unwrap();
        view.messages.into_iter().flatten().collect()
    }
}

/// 190-01112-12 Rev. M, table 1-2.
#[test]
fn it_says_that_it_hears_nothing_of_the_navigator() {
    let mut bench = Bench::new();
    bench.wait(120.0);
    assert_eq!(bench.messages(), []);
    let lost = Failure::Navigator(NavigatorFailure::Lost);
    bench.failures.fail(lost);
    bench.wait(1.0);
    assert_eq!(bench.messages(), [Message::NoNavigator]);
}

/// It is lit as the cockpit is until the crew sets its light.
#[test]
fn it_is_told_of_the_light_in_the_cockpit() {
    let mut bench = Bench::new();
    let light = |bench: &Bench| bench.standby().light();
    bench.readings.cockpit_lux = Some(100_000.0);
    bench.step();
    let day = light(&bench).unwrap();
    bench.readings.cockpit_lux = Some(0.1);
    bench.step();
    assert!(light(&bench).unwrap() < day);
}

/// 190-01112-12 Rev. M, sec. 1.5.2: the knob, pressed, opens the menu.
#[test]
fn its_knob_is_told_to_it() {
    let mut bench = Bench::new();
    let is_open = |bench: &Bench| bench.standby().view().unwrap().window.is_some();
    assert!(!is_open(&bench));
    bench.told.standby.knob_is_down = true;
    bench.step();
    assert!(is_open(&bench));
}
