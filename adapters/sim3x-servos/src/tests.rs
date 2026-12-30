//! What the servos do whichever simulator they are in. How they fly an aircraft is tested
//! with the adapters.

use sim3x_avionics::sensed::{Attitude, Sensed, Yoke};
use sim3x_avionics::suite::afcs::{Commands, EnvelopePush, Push, ServoCommands, share_of};

use crate::{Controls, Gains, Protection, Servos};

fn level() -> Sensed {
    Sensed {
        attitude: Some(Attitude::default()),
        ..Sensed::default()
    }
}

fn asked(roll_deg: f64, pitch_deg: f64) -> ServoCommands {
    ServoCommands {
        follow: Some(Commands {
            roll_deg,
            pitch_deg,
        }),
        ..ServoCommands::default()
    }
}

#[test]
fn right_and_nose_up_are_positive() {
    let mut servos = Servos::new(Gains::LIGHT_AIRCRAFT);
    let at = (&level(), Controls::default());
    let moved = servos
        .drive(&asked(10.0, 5.0), Yoke::default(), at, 0.02)
        .unwrap();
    assert!(moved.roll > 0.0 && moved.pitch > 0.0, "{moved:?}");
    let nose_up = Yoke {
        disconnect: false,
        trim: 1,
    };
    let trimmed = Servos::new(Gains::LIGHT_AIRCRAFT)
        .drive(&ServoCommands::default(), nose_up, at, 0.5)
        .unwrap();
    assert!((trimmed.trim - 0.03).abs() < 1e-12, "{trimmed:?}");
    assert_eq!([trimmed.roll, trimmed.pitch], [0.0; 2]);
    let failed = ServoCommands {
        trim_dead: true,
        ..ServoCommands::default()
    };
    let moved = Servos::new(Gains::LIGHT_AIRCRAFT).drive(&failed, nose_up, at, 0.5);
    assert_eq!(moved, None, "a failed autopilot takes the switch with it");
}

#[test]
fn the_gains_given_are_those_it_works_with() {
    let weak = Gains {
        roll: [0.01, 0.0],
        most: 0.05,
        ..Gains::LIGHT_AIRCRAFT
    };
    let at = (&level(), Controls::default());
    let put = |roll_deg| {
        let moved = Servos::new(weak).drive(&asked(roll_deg, 0.0), Yoke::default(), at, 0.02);
        moved.unwrap().roll
    };
    assert!((put(2.0) - 0.024).abs() < 1e-12);
    assert_eq!(put(40.0), 0.05, "no more than the most");
}

#[test]
fn without_an_attitude_the_pilot_has_the_controls() {
    let mut servos = Servos::new(Gains::LIGHT_AIRCRAFT);
    let blind = (&Sensed::default(), Controls::default());
    let moved = servos.drive(&asked(10.0, 5.0), Yoke::default(), blind, 0.02);
    assert_eq!(moved, None);
}

#[test]
fn protection_takes_its_share_of_a_control_and_no_more() {
    let banked = Sensed {
        attitude: Some(Attitude {
            roll_deg: 60.0,
            pitch_deg: 3.0,
            ..Attitude::default()
        }),
        ..Sensed::default()
    };
    let toward_level = |strength| Push {
        toward_deg: 30.0,
        strength,
    };
    let push = |strength| EnvelopePush {
        roll: Some(toward_level(strength)),
        pitch: None,
    };
    let mut protection = Protection::new(Gains::LIGHT_AIRCRAFT);
    let mut after = |strength, seconds: f64| {
        let mut adds = [0.0; 2];
        for _ in 0..(seconds / 0.02) as usize {
            adds = protection.push(&push(strength), &banked, 0.02).unwrap();
        }
        adds
    };
    assert_eq!(
        after(1.0, 20.0),
        [-0.45, 0.0],
        "to the left, and no elevator"
    );
    assert_eq!(
        after(0.2, 1.0),
        [-share_of(&toward_level(0.2)), 0.0],
        "a weaker push lets go of the rest"
    );
    let none = protection.push(&EnvelopePush::default(), &banked, 0.02);
    assert_eq!(none, None);
    let blind = protection.push(&push(1.0), &Sensed::default(), 0.02);
    assert_eq!(blind, None, "without an attitude there is no way back");
}

/// Where the database has the ground more than 500 feet too low, the avionics take an aircraft
/// that is parked for one that flies too slowly, and ask for the nose to go down.
#[test]
fn nothing_is_pushed_on_the_ground() {
    let asked = EnvelopePush {
        roll: None,
        pitch: Some(Push {
            toward_deg: -3.0,
            strength: 1.0,
        }),
    };
    let mut sensed = level();
    sensed.on_ground = true;
    let mut protection = Protection::new(Gains::LIGHT_AIRCRAFT);
    assert_eq!(protection.push(&asked, &sensed, 0.02), None);
    sensed.on_ground = false;
    let [aileron, elevator] = protection.push(&asked, &sensed, 0.02).unwrap();
    assert!(aileron == 0.0 && elevator < 0.0, "{aileron} {elevator}");
    sensed.on_ground = true;
    assert_eq!(protection.push(&asked, &sensed, 0.02), None, "it lands");
}

/// A bank that is pushed back comes ever nearer to where the push ends, with less and less of it.
#[test]
fn a_push_that_nobody_feels_is_none() {
    let push = |strength| EnvelopePush {
        roll: Some(Push {
            toward_deg: -40.0,
            strength,
        }),
        pitch: None,
    };
    let mut protection = Protection::new(Gains::LIGHT_AIRCRAFT);
    assert!(protection.push(&push(0.01), &level(), 0.02).is_some());
    assert_eq!(protection.push(&push(0.001), &level(), 0.02), None);
    assert!(protection.push(&push(0.01), &level(), 0.02).is_some());
}

#[test]
fn a_limited_push_takes_no_more_than_its_limit() {
    let asked = EnvelopePush {
        roll: Some(Push {
            toward_deg: -40.0,
            strength: 1.0,
        }),
        pitch: None,
    };
    let mut protection = Protection::new(Gains::LIGHT_AIRCRAFT).limited(0.1);
    for _ in 0..2 {
        let adds = (0..500).map(|_| protection.push(&asked, &level(), 0.02).unwrap());
        assert_eq!(adds.last(), Some([-0.1, 0.0]));
        // It holds for the next push too.
        let none = protection.push(&EnvelopePush::default(), &level(), 0.02);
        assert_eq!(none, None);
    }
}

/// Flies for `seconds` as `asked` from where the `controls` stand, in an aircraft whose nose
/// does not follow, so that the elevator servo has to hold it.
fn flown(
    servos: &mut Servos,
    asked: &ServoCommands,
    yoke: Yoke,
    controls: &mut Controls,
    seconds: f64,
) {
    for _ in 0..(seconds / 0.02) as usize {
        let moved = servos.drive(asked, yoke, (&level(), *controls), 0.02);
        *controls = moved.unwrap_or(*controls);
    }
}

#[test]
fn the_motor_stands_still_while_the_automatic_trim_is_dead() {
    let runs = asked(0.0, 5.0);
    let stands = ServoCommands {
        auto_trim_dead: true,
        ..runs
    };
    let mut servos = Servos::new(Gains::LIGHT_AIRCRAFT);
    let mut controls = Controls::default();
    let hands_off = Yoke::default();
    flown(&mut servos, &stands, hands_off, &mut controls, 10.0);
    assert_eq!(controls.trim, 0.0);
    assert!(controls.pitch > 0.0, "the elevator is still flown");
    let held = servos.report(hands_off).pitch_effort;
    assert!(held > 0.5, "what it holds is told: {held}");

    flown(&mut servos, &runs, hands_off, &mut controls, 1.0);
    let trimmed = controls.trim;
    assert!(trimmed > 0.0, "it trims as soon as it may");
    flown(&mut servos, &stands, hands_off, &mut controls, 1.0);
    assert_eq!(controls.trim, trimmed, "and stops where it is");
}

/// On the ground the switch works. That of a failed motor does not, whoever flies.
#[test]
fn the_switch_is_dead_with_the_motor_and_not_with_the_automatic_trim() {
    let nose_up = Yoke {
        disconnect: false,
        trim: 1,
    };
    for follow in [None, asked(0.0, 5.0).follow] {
        for (trim_dead, wanted) in [(false, 0.06), (true, 0.0)] {
            let asked = ServoCommands {
                follow,
                trim_dead,
                auto_trim_dead: true,
                ..ServoCommands::default()
            };
            let mut controls = Controls::default();
            let mut servos = Servos::new(Gains::LIGHT_AIRCRAFT);
            flown(&mut servos, &asked, nose_up, &mut controls, 1.0);
            let off = controls.trim - wanted;
            assert!(off.abs() < 1e-9, "{follow:?} {trim_dead}: {controls:?}");
        }
    }
}
