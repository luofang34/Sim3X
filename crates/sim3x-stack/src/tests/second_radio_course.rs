//! The needle of the second radio, by what its receiver gives.

use alloc::borrow::ToOwned;

use sim3x_avionics::sensed::units::NavFault;
use sim3x_avionics::sensed::{NavGuidance, NavSignal};
use sim3x_second_radio::{Function, Look, Lower, Pointer, Side};

use super::*;

impl Bench {
    /// The crew has chosen the needle in the menu of the unit.
    fn with_needle() -> Self {
        let mut bench = Self::new();
        for action in [
            Action::Down(Key::Menu),
            Action::Up(Key::Menu),
            Action::Inner(4),
            Action::Down(Key::DoubleKnob),
            Action::Up(Key::DoubleKnob),
            Action::Down(Key::UpperSoft),
            Action::Up(Key::UpperSoft),
        ] {
            bench.work(action);
        }
        let memory = bench.stack.second_radio().unwrap().memory();
        assert_eq!(memory.function, Function::Cdi);
        bench
    }

    /// Its receiver hears a range on `khz` whose `radial_deg` the aircraft is on.
    fn receives_range(&mut self, khz: u32, radial_deg: f64) {
        self.readings.nav[1] = Some(NavSignal {
            khz,
            ident: "ABC".to_owned(),
            guidance: NavGuidance::Vor { radial_deg },
            dme_nm: None,
        });
        self.step();
    }

    fn pointer(&self) -> Option<Pointer> {
        let view = self.stack.second_radio().unwrap().view().unwrap();
        let Side::Nav(nav) = view.side else {
            panic!("{view:?}");
        };
        let Lower::Cdi(needle) = nav.lower else {
            panic!("{nav:?}");
        };
        // It was just chosen, and nothing but the knob can enter its course.
        assert_eq!(needle.look, Look::Framed);
        needle.pointer
    }
}

/// The unit has a course of its own: that of the display is for the display.
#[test]
fn the_needle_goes_by_the_own_channel_and_the_own_course() {
    let mut bench = Bench::with_needle();
    let [_, _, khz, _] = bench.tuned();
    bench.receives_range(khz, 5.0);
    let pointer = bench.pointer().unwrap();
    assert_eq!((pointer.is_to, pointer.right), (false, 5.0));
    bench.readings.nav[0] = None;
    bench.step();
    assert_eq!(bench.pointer(), Some(pointer));
}

#[test]
fn a_receiver_that_fails_has_no_needle_in_the_middle() {
    let mut bench = Bench::with_needle();
    let [_, _, khz, _] = bench.tuned();
    bench.receives_range(khz, 0.0);
    assert!(bench.pointer().is_some());
    bench.failures.fail(Failure::Nav(2, NavFault::Failed));
    bench.step();
    assert_eq!(bench.pointer(), None);
}
