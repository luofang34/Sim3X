use super::{Motion, Timers};

fn moving(speed_kt: f64, on_ground: bool) -> Motion {
    Motion {
        speed_kt,
        on_ground,
    }
}

#[test]
fn a_flight_begins_at_thirty_knots_off_the_ground() {
    let mut timers = Timers::default();
    timers.step(moving(60.0, true), 1.0);
    assert!(!timers.flying, "still rolling");
    timers.step(moving(29.0, false), 1.0);
    assert!(!timers.flying, "too slow to fly");
    timers.step(moving(30.0, false), 1.0);
    assert!(timers.flying);
}

#[test]
fn a_flight_ends_after_rolling_slower_than_thirty_knots_for_a_while() {
    let mut timers = Timers::default();
    timers.step(moving(90.0, false), 1.0);
    let mut roll = |speed_kt, seconds: u8| {
        for _ in 0..seconds {
            timers.step(moving(speed_kt, true), 1.0);
        }
        timers.flying
    };
    assert!(roll(31.0, 60), "fast enough to take off again");
    assert!(roll(29.0, 19));
    assert!(!roll(29.0, 1));
}
