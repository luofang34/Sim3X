//! Envelope protection: where it watches, how hard it pushes, and when it levels.

use super::table::cruise;
use super::*;
use crate::demo::STEP_S;
use crate::sensed::Sensed;
use crate::sensed::failures::Failures;
use crate::suite::afcs::{Afcs, EnvelopePush, Push, ServoTest};

/// Steeply banked by hand at `height_ft` over the ground.
fn banked(height_ft: f64) -> Flier {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    at_height(&mut flier, height_ft);
    flier.hands = Some([55.0, 3.0]);
    flier.roll_deg = 55.0;
    flier
}

fn at_height(flier: &mut Flier, height_ft: f64) {
    flier.altitude_ft = FIELD_FT + height_ft;
    flier.vs_fpm = 0.0;
}

fn pushes(flier: &Flier) -> bool {
    flier.suite.afcs.shown().protection.push != EnvelopePush::default()
}

fn watches(flier: &Flier) -> bool {
    flier.suite.afcs.shown().protection.watches
}

fn without_height(sensed: &mut Sensed) {
    sensed.gps = None;
}

/// Three satellites are left: a place without an altitude.
fn flat(sensed: &mut Sensed) {
    let mut failures = Failures::default();
    assert!(failures.switch("gps-three-satellites", true));
    failures.apply(sensed);
    assert!(sensed.gps.is_some());
}

#[test]
fn it_watches_from_500_feet_up_and_no_longer_below_200() {
    let mut flier = banked(150.0);
    for (height_ft, watches) in [
        (150.0, false),
        (450.0, false),
        (520.0, true),
        (260.0, true),
        (180.0, false),
        (450.0, false),
    ] {
        at_height(&mut flier, height_ft);
        flier.fly(0.1);
        assert_eq!(pushes(&flier), watches, "p. 284, {height_ft} ft");
    }
    // With the autopilot on there is nobody to push against.
    let mut flown = banked(3_000.0);
    press(&mut flown, AfcsKey::Autopilot);
    flown.roll_deg = 55.0;
    flown.fly(0.1);
    assert!(!pushes(&flown), "p. 284");
}

/// The push against the pitch at `tas_kt`.
fn at_speed(tas_kt: f64, fault: fn(&mut Sensed)) -> Option<Push> {
    ias_and_push(tas_kt, fault).1
}

fn ias_and_push(tas_kt: f64, fault: fn(&mut Sensed)) -> (f64, Option<Push>) {
    let mut flier = cruise();
    flier.fly(1.0);
    flier.fault = fault;
    flier.hands = Some([0.0, 3.0]);
    flier.tas_kt = tas_kt;
    flier.fly(STEP_S);
    let push = flier.suite.afcs.shown().protection.push.pitch;
    (flier.suite.sensed.air.unwrap().ias_kt, push)
}

/// The airspeed the pushing begins at, between a true airspeed that is left alone and one
/// that is pushed back.
fn begins_at(mut free_kt: f64, mut pushed_kt: f64) -> f64 {
    let mut found = 0.0;
    for _ in 0..12 {
        let between = f64::midpoint(free_kt, pushed_kt);
        let (ias_kt, push) = ias_and_push(between, |_| {});
        let side = if push.is_some() {
            &mut pushed_kt
        } else {
            &mut free_kt
        };
        *side = between;
        found = ias_kt;
    }
    found
}

#[test]
fn pushing_begins_below_50_knots_and_past_the_speed_never_to_be_exceeded() {
    let never_exceed = cruise().suite.aircraft.speeds.never_exceed_kt;
    for (pushed_kt, begins) in [(40.0, 50.0), (190.0, never_exceed + 1.0)] {
        let found = begins_at(110.0, pushed_kt);
        assert!((found - begins).abs() < 0.1, "{found} {begins}");
    }
}

#[test]
fn a_low_and_a_high_speed_are_pushed_back() {
    assert_eq!(at_speed(110.0, |_| {}), None);
    let slow = at_speed(50.0, |_| {}).unwrap();
    assert!(slow.toward_deg < 3.0, "p. 284, the nose goes down");
    let fast = at_speed(175.0, |_| {}).unwrap();
    assert!(fast.toward_deg > 3.0, "p. 284, the nose goes up");
    // Near the ground a low speed may be a landing.
    assert_eq!(at_speed(50.0, without_height), None, "p. 284");
    assert!(at_speed(175.0, without_height).is_some());
}

#[test]
fn a_position_without_an_altitude_leaves_the_protection_what_no_position_leaves_it() {
    assert!(at_speed(50.0, |_| {}).is_some());
    assert_eq!(at_speed(50.0, flat), None);
    assert!(at_speed(175.0, flat).is_some());
    assert!(levels(3_000.0, 3_000.0, |_| {}));
    assert!(!levels(3_000.0, 3_000.0, flat));
}

#[test]
fn a_low_nose_is_pushed_up_the_harder_the_lower_it_is() {
    let mut flier = cruise();
    let mut push_at = |pitch_deg: f64| {
        flier.hands = Some([0.0, pitch_deg]);
        flier.pitch_deg = pitch_deg;
        flier.tas_kt = 110.0;
        at_height(&mut flier, 3_000.0);
        flier.fly(STEP_S);
        flier.suite.afcs.shown().protection.push.pitch
    };
    assert_eq!(push_at(-14.0), None);
    let first = push_at(-15.5).unwrap();
    let more = push_at(-18.0).unwrap();
    let most = push_at(-20.5).unwrap();
    assert!(first.toward_deg > -15.5, "p. 288, up");
    assert!(first.strength < more.strength && more.strength < most.strength);
    assert!((most.strength - 1.0).abs() < 1e-9);
    assert!(
        (push_at(-19.0).unwrap().strength - 1.0).abs() < 1e-9,
        "held"
    );
    assert!(
        push_at(-11.0).is_some(),
        "still outside the pitch it lets go at"
    );
    assert_eq!(push_at(-9.5), None);
}

#[test]
fn a_bank_is_pushed_back_from_the_least_force_at_30_to_the_greatest_at_60() {
    let mut flier = cruise();
    let mut push_at = |roll_deg: f64| {
        flier.hands = Some([roll_deg, 3.0]);
        flier.roll_deg = roll_deg;
        flier.tas_kt = 110.0;
        at_height(&mut flier, 3_000.0);
        flier.fly(STEP_S);
        let push = flier.suite.afcs.shown().protection.push.roll;
        push.map(|push| push.strength)
    };
    assert_eq!(push_at(44.0), None, "it begins at 45");
    let near = |strength: Option<f64>, wanted: f64| (strength.unwrap() - wanted).abs() < 0.02;
    assert!(near(push_at(46.0), 16.0 / 30.0), "p. 287");
    assert!(near(push_at(55.0), 25.0 / 30.0));
    assert!(
        near(push_at(33.0), 3.0 / 30.0),
        "p. 287, weaker on the way back"
    );
    assert_eq!(push_at(29.0), None, "p. 287, it lets go at 30");
    assert!(near(push_at(-61.0), 1.0));
    assert!(near(push_at(-50.0), 1.0), "p. 288, held until inside again");
}

#[test]
fn ten_seconds_within_twenty_level_the_aircraft_though_not_in_one_piece() {
    // Four seconds of pushing and three of peace: ten of them within seventeen.
    let mut flier = banked(3_000.0);
    let mut pushed_s = 0.0;
    for _ in 0..6 {
        for (roll_deg, seconds) in [(55.0, 4.0), (0.0, 3.0)] {
            flier.hands = Some([roll_deg, 3.0]);
            flier.roll_deg = roll_deg;
            for _ in 0..(seconds / 0.1) as u32 {
                flier.fly(0.1);
                if flier.suite.afcs.is_engaged() {
                    assert!((9.5..=10.5).contains(&pushed_s), "p. 285, {pushed_s}");
                    assert_eq!(modes(&flier), (Lateral::Level, Vertical::Level));
                    return;
                }
                pushed_s += if pushes(&flier) { 0.1 } else { 0.0 };
            }
        }
    }
    panic!("never levelled after {pushed_s} seconds");
}

/// Eleven seconds of pushing in two pieces: they count when no more than twenty seconds lie
/// between the beginning of the one and the end of the other.
#[test]
fn the_ten_seconds_must_lie_within_twenty() {
    for (peace_s, levelled) in [(8.5, true), (11.5, false)] {
        let mut flier = banked(3_000.0);
        for (roll_deg, seconds) in [(55.0, 5.5), (0.0, peace_s), (55.0, 5.5)] {
            flier.hands = Some([roll_deg, 3.0]);
            flier.roll_deg = roll_deg;
            assert!(!flier.suite.afcs.is_engaged(), "after {peace_s}");
            flier.fly(seconds);
        }
        assert_eq!(flier.suite.afcs.is_engaged(), levelled, "p. 285, {peace_s}");
    }
}

#[test]
fn three_seconds_in_every_ten_never_level_it() {
    let mut flier = banked(3_000.0);
    for _ in 0..8 {
        for (roll_deg, seconds) in [(55.0, 3.0), (0.0, 7.0)] {
            flier.hands = Some([roll_deg, 3.0]);
            flier.roll_deg = roll_deg;
            flier.fly(seconds);
            assert!(!flier.suite.afcs.is_engaged(), "p. 285");
        }
    }
}

/// The guide of the standby instrument for the same autopilot, p. 67: without a height over
/// the ground protection arms on the ground already, and only then.
#[test]
fn it_watches_at_once_while_no_height_is_known() {
    let mut flier = banked(50.0);
    flier.fly(0.1);
    assert!(!watches(&flier) && !pushes(&flier));
    flier.fault = without_height;
    flier.fly(0.1);
    assert!(watches(&flier) && pushes(&flier));
    flier.fault = |_| {};
    at_height(&mut flier, 50.0);
    flier.fly(0.1);
    assert!(!watches(&flier) && !pushes(&flier));
}

/// Whether the autopilot comes in when it is pushed for long enough: first at one height
/// over the ground, then at another.
fn levels(first_ft: f64, then_ft: f64, fault: fn(&mut Sensed)) -> bool {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.suite = crate::suite::Suite::new(crate::aircraft::c172s("N12345"));
    at_height(&mut flier, first_ft);
    flier.fly(0.1);
    flier.fault = fault;
    flier.hands = Some([55.0, 3.0]);
    for _ in 0..150 {
        at_height(&mut flier, then_ft);
        flier.roll_deg = 55.0;
        flier.fly(0.1);
    }
    assert!(pushes(&flier) || flier.suite.afcs.is_engaged());
    flier.suite.afcs.is_engaged()
}

#[test]
fn it_levels_only_after_2000_feet_and_no_longer_below_1500() {
    assert!(
        !levels(600.0, 1_900.0, |_| {}),
        "p. 285, never above 2000 ft"
    );
    assert!(levels(600.0, 2_100.0, |_| {}));
    assert!(levels(2_100.0, 1_600.0, |_| {}), "p. 285, once above it");
    assert!(!levels(2_100.0, 1_400.0, |_| {}), "p. 285, below 1500 ft");
    assert!(!levels(3_000.0, 3_000.0, without_height), "p. 285");
}

#[test]
fn the_level_key_has_no_limit_of_height() {
    for height_ft in [100.0, 800.0, 3_000.0] {
        let mut flier = banked(height_ft);
        flier.fly(STEP_S);
        press(&mut flier, AfcsKey::Level);
        assert!(flier.suite.afcs.is_engaged(), "p. 285, {height_ft} ft");
        assert_eq!(modes(&flier), (Lateral::Level, Vertical::Level));
    }
}

/// The avionics have just come on, high enough for protection to level the aircraft.
fn switched_on() -> Flier {
    let mut flier = banked(3_000.0);
    flier.suite = crate::suite::Suite::new(crate::aircraft::c172s("N12345"));
    flier.uptime_s = 0.0;
    flier
}

/// Holds the aircraft at a `bank_pitch` and a true airspeed for one step.
fn hold(flier: &mut Flier, bank_pitch: [f64; 2], tas_kt: f64) {
    [flier.roll_deg, flier.pitch_deg] = bank_pitch;
    flier.hands = Some(bank_pitch);
    flier.tas_kt = tas_kt;
    at_height(flier, 3_000.0);
    flier.fly(STEP_S);
}

/// Assumed: servos under test are not known to work yet. 190-02291-02 does not say it. Its
/// section 2 has the autopilot wait for the test and does not name protection, and the
/// conditions of protection in section 7 do not name the test.
#[test]
fn no_limit_is_pushed_back_while_the_servos_test_themselves() {
    for (bank_pitch, tas_kt) in [
        ([55.0, 3.0], 110.0),
        ([0.0, -20.0], 110.0),
        ([0.0, 25.0], 110.0),
        ([0.0, 3.0], 175.0),
        ([0.0, 3.0], 50.0),
    ] {
        let mut flier = switched_on();
        let mut tested_s = 0.0;
        while flier.uptime_s < 9.0 {
            hold(&mut flier, bank_pitch, tas_kt);
            let testing = flier.suite.afcs.shown().servos.test == ServoTest::Runs;
            tested_s += if testing { STEP_S } else { 0.0 };
            let at = (bank_pitch, tas_kt, flier.uptime_s);
            assert_eq!(pushes(&flier), !testing, "{at:?}");
            assert_eq!(watches(&flier), !testing, "{at:?}");
        }
        assert!((7.9..8.1).contains(&tested_s), "{tested_s}");
    }
}

/// Assumed with it: what was flown during the test does not count toward the ten seconds.
#[test]
fn it_levels_ten_seconds_after_the_test_and_no_sooner() {
    let mut flier = switched_on();
    while !flier.suite.afcs.is_engaged() {
        assert!(flier.uptime_s < 19.0, "never levelled");
        hold(&mut flier, [55.0, 3.0], 110.0);
    }
    let after_s = flier.uptime_s - 8.0;
    assert!((9.9..10.2).contains(&after_s), "{after_s}");
    assert_eq!(modes(&flier), (Lateral::Level, Vertical::Level));
    assert!(flier.suite.afcs.director().is_some() && !pushes(&flier));
    assert!(heard(&flier, Sound::EngagingAutopilot));
}

/// The end of the test alone does not make it push: it needs all that it needs at any time.
#[test]
fn after_the_test_it_still_needs_servos_an_attitude_and_a_free_button() {
    let faults: [fn(&mut Sensed); 3] = [
        |sensed| sensed.servos.available = false,
        |sensed| sensed.attitude = None,
        |sensed| sensed.servos.disconnect_held = true,
    ];
    for (case, fault) in faults.into_iter().enumerate() {
        let mut flier = switched_on();
        flier.fly(7.0);
        // Shorter than the button has to be held to turn protection off.
        flier.fault = fault;
        while flier.uptime_s < 10.0 {
            hold(&mut flier, [55.0, 3.0], 110.0);
            assert!(!pushes(&flier) && !flier.suite.afcs.is_engaged(), "{case}");
        }
        flier.fault = |_| {};
        hold(&mut flier, [55.0, 3.0], 110.0);
        assert!(pushes(&flier), "{case}");
    }
}

/// It couples as the key does, so what that asks for and answers holds here too.
#[test]
fn it_engages_the_autopilot_the_way_the_level_key_does() {
    let damped = || {
        let mut flier = banked(3_000.0);
        flier.suite.aircraft.autopilot.fitted.yaw_damper = true;
        flier.suite.afcs = Afcs::tested(&flier.suite.aircraft);
        flier
    };
    let [mut by_key, mut by_itself] = [damped(), damped()];
    press(&mut by_key, AfcsKey::Level);
    let levelled = |flier: &Flier| flier.suite.afcs.is_engaged();
    assert!(by_itself.fly_until(12.0, levelled));
    let state = |flier: &Flier| {
        let afcs = &flier.suite.afcs;
        let armed = afcs.vertical_armed();
        (
            modes(flier),
            afcs.director().is_some(),
            afcs.shown().is_yaw_damped,
            armed,
        )
    };
    assert_eq!(state(&by_itself), state(&by_key));
}

/// Weight on the wheels, no height, and these attitudes and this airspeed.
fn on_wheels(sensed: &mut Sensed, [bank_deg, pitch_deg]: [f64; 2], ias_kt: f64) {
    without_height(sensed);
    sensed.on_ground = true;
    let attitude = sensed.attitude.as_mut().unwrap();
    [attitude.roll_deg, attitude.pitch_deg] = [bank_deg, pitch_deg];
    sensed.air.as_mut().unwrap().ias_kt = ias_kt;
}

/// Without a height it is armed on the ground already. Nothing that happens there is beyond a
/// limit: a low speed is none while the height is not known.
#[test]
fn armed_on_the_ground_it_pushes_at_nobody_who_taxis_takes_off_or_lands() {
    type Case = fn(&mut Sensed);
    let cases: [(&str, Case); 8] = [
        ("parked", |sensed| on_wheels(sensed, [0.0, 2.0], 0.0)),
        ("taxi on a slope", |sensed| {
            on_wheels(sensed, [6.0, -3.0], 12.0);
        }),
        ("wind under a wing", |sensed| {
            on_wheels(sensed, [-15.0, 4.0], 35.0);
        }),
        ("take-off run", |sensed| {
            on_wheels(sensed, [0.0, 2.0], 45.0);
        }),
        ("rotation", |sensed| on_wheels(sensed, [3.0, 13.0], 55.0)),
        ("landing", |sensed| on_wheels(sensed, [-8.0, 12.0], 48.0)),
        ("hard on the nose wheel", |sensed| {
            on_wheels(sensed, [0.0, -6.0], 60.0);
        }),
        ("fast", |sensed| on_wheels(sensed, [0.0, 0.0], 120.0)),
    ];
    let mut flier = cruise();
    for (case, fault) in cases {
        flier.fault = fault;
        flier.fly(1.0);
        assert!(watches(&flier), "{case}");
        assert!(!pushes(&flier), "{case}");
    }
    flier.fault = |sensed| {
        on_wheels(sensed, [0.0, 2.0], 0.0);
        sensed.air = None;
    };
    flier.fly(1.0);
    assert!(!pushes(&flier), "no airspeed");
    flier.fault = |sensed| on_wheels(sensed, [50.0, 2.0], 60.0);
    flier.fly(1.0);
    assert!(pushes(&flier), "armed it is");
}

/// Steps in which no time passes, as a host may make them while it stands still.
fn stand_still(flier: &mut Flier, steps: usize) {
    for _ in 0..steps {
        let sensed = flier.suite.sensed.clone();
        flier.suite.step(sensed, 0.0, &flier.world);
    }
}

#[test]
fn what_it_remembers_does_not_grow_while_no_time_passes() {
    for mut flier in [cruise(), banked(3_000.0)] {
        flier.fly(1.0);
        let size = |flier: &Flier| postcard::to_allocvec(&flier.suite.afcs).unwrap().len();
        let before = size(&flier);
        stand_still(&mut flier, 1_000);
        assert_eq!(size(&flier), before);
    }
}

#[test]
fn what_was_pushed_before_time_stood_still_counts_after_it() {
    let mut flier = banked(3_000.0);
    let levelled = |flier: &Flier| flier.suite.afcs.is_engaged();
    assert!(!flier.fly_until(6.0, levelled));
    stand_still(&mut flier, 100);
    assert!(!levelled(&flier) && pushes(&flier));
    assert!(!flier.fly_until(3.0, levelled));
    assert!(flier.fly_until(1.5, levelled));
}
