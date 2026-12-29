use sim3x_lines::SupplyInput;

use crate::*;

const SUPPLY: SupplyLimits = SupplyLimits {
    least_volts: 9.0,
    rides_through_s: 0.5,
};
const UNIT: UnitLimits = UnitLimits {
    starts_in_s: 1.0,
    fails_after_s: 60.0,
};
const LINE: LineLimits = LineLimits {
    broken_after_s: 0.5,
};
const STEP_S: f64 = 0.25;

/// One unit with its supply, its line to a receiver and one key.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Bench {
    supply: Supply,
    unit: Unit,
    line: Line,
    key: Key,
    presses: u32,
}

/// What the bench is given in one step.
#[derive(Clone, Copy)]
struct Given {
    supply: SupplyInput,
    is_faulty: bool,
    switch: Option<bool>,
    has_message: bool,
    is_down: bool,
}

impl Bench {
    fn step(&mut self, given: Given) {
        self.supply.follow(given.supply, STEP_S, &SUPPLY);
        let now = Condition {
            supply: self.supply,
            is_faulty: given.is_faulty,
        };
        self.unit.follow(now, STEP_S, &UNIT);
        match given.switch {
            Some(true) => self.unit.switch_on(),
            Some(false) => self.unit.switch_off(),
            None => {}
        }
        let sender = self.unit.state();
        self.line.follow(sender, given.has_message, STEP_S, &LINE);
        let is_pressed = self.key.follow(given.is_down, now.supply.is_feeding());
        self.presses = self.presses.wrapping_add(u32::from(is_pressed));
    }
}

/// Ten seconds with two losses of power, one of them short, a fault, missing readings, gaps in
/// the messages, the unit switched off and on again, and a key that is worked throughout.
fn flight() -> [Given; 40] {
    core::array::from_fn(|at| Given {
        supply: match at {
            8 | 16..=21 => SupplyInput::Volts(0.0),
            0 | 9 | 30..=33 => SupplyInput::NoReading,
            34 => SupplyInput::Volts(f64::NAN),
            _ => SupplyInput::Volts(28.0),
        },
        is_faulty: (27..=29).contains(&at),
        switch: match at {
            35 => Some(false),
            37 => Some(true),
            _ => None,
        },
        has_message: !(11..=13).contains(&at) && at != 36,
        is_down: at % 5 < 2,
    })
}

#[test]
fn the_flight_brings_the_unit_on_twice_and_into_every_state() {
    let mut bench = Bench::default();
    let states = flight().map(|given| {
        bench.step(given);
        bench.unit.state()
    });
    assert_eq!(bench.unit.times_on(), 2);
    assert!(states.contains(&UnitState::Unknown));
    assert!(states.contains(&UnitState::Silent));
    assert!(states.contains(&UnitState::OffByKey));
    assert!(states.contains(&UnitState::Starting { for_s: 0.5 }));
    assert!(states.contains(&UnitState::Working));
    assert!(states.contains(&UnitState::Failed(Cause::Fault)));
}

#[test]
fn a_copy_taken_at_any_moment_goes_on_twice_with_the_same_result() {
    let flight = flight();
    for middle in 0..=flight.len() {
        let (before, rest) = flight.split_at(middle);
        let mut first = Bench::default();
        before.iter().for_each(|given| first.step(*given));
        let mut second = first;
        // The end alone would not do: a state that went astray comes right again by itself.
        let mut passed = [Bench::default(); 40];
        for (given, passed) in rest.iter().zip(&mut passed) {
            first.step(*given);
            *passed = first;
        }
        for (at, (given, passed)) in rest.iter().zip(&passed).enumerate() {
            second.step(*given);
            assert_eq!(second, *passed, "{at} steps after a copy at {middle}");
        }
    }
}

#[test]
fn a_short_loss_of_power_does_not_start_the_unit_anew() {
    let mut bench = Bench::default();
    for given in flight().iter().take(16) {
        bench.step(*given);
    }
    assert_eq!(bench.unit.times_on(), 0);
    assert_eq!(bench.unit.state(), UnitState::Working);
}

#[test]
fn a_copy_remembers_a_key_that_is_down_and_a_unit_that_was_switched_off() {
    let mut key = Key::default();
    assert!(!key.follow(false, true));
    assert!(key.follow(true, true));
    let mut copy = key;
    assert!(!copy.follow(true, true));

    let mut unit = Unit::default();
    unit.switch_off();
    let mut copy = unit;
    let now = Condition {
        supply: Supply::On,
        is_faulty: false,
    };
    copy.follow(now, STEP_S, &UNIT);
    assert_eq!(copy.state(), UnitState::OffByKey);
}

#[test]
fn a_message_that_comes_again_has_to_be_read_again() {
    let mut notices = Notices::of(['a', 'b', 'c']);
    notices.follow(|_| false);
    assert_eq!(
        (notices.standing().count(), notices.has_unread()),
        (0, false)
    );
    notices.follow(|message| message != 'a');
    assert!(notices.standing().eq(['b', 'c']) && notices.has_unread());
    notices.read(1);
    assert!(notices.has_unread(), "the first of those that stand");
    notices.read(0);
    assert!(!notices.has_unread());
    // It stands on and has been read.
    notices.follow(|message| message == 'c');
    assert!(notices.standing().eq(['c']) && !notices.has_unread());
    notices.follow(|_| true);
    assert!(notices.has_unread(), "the others are new");
    notices.read_all();
    assert!(!notices.has_unread() && notices.standing().count() == 3);
}
