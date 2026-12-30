//! What is left of a turn when that which was followed is lost in it.

use super::table::{on_course, on_localizer, on_radial, press as press_all, tune};
use super::*;

/// The autopilot turns toward a heading far to the right.
fn turning_by_heading() -> Flier {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.send(Command::Select(Select::HeadingToCurrent));
    press_all(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Heading]);
    flier.send(Command::Select(Select::TurnHeading(90)));
    flier
}

/// The autopilot turns back to a course the aircraft was blown off to the left.
fn turning_back(start: fn() -> Flier) -> Flier {
    let mut flier = start();
    press_all(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
    flier.fly(1.0);
    flier.heading_true -= 60.0;
    flier
}

/// Roll hold after a loss levels the wings, though it holds the bank when the crew chooses
/// it.
#[test]
fn whatever_is_lost_in_a_turn_the_wings_are_levelled() {
    type Lose = fn(&mut Flier);
    let without_heading: Lose = |flier| {
        flier.fault = |sensed| {
            if let Some(attitude) = &mut sensed.attitude {
                attitude.heading_deg = None;
            }
        }
    };
    let without_plan: Lose = |flier| flier.send(Command::Plan(PlanCommand::Clear));
    let other_station: Lose = |flier| tune(flier, 113_000);
    let without_signal: Lose = |flier| flier.fault = |sensed| sensed.nav = [None, None];
    for (lost, mut flier, lose) in [
        (Lateral::Heading, turning_by_heading(), without_heading),
        (Lateral::Gps, turning_back(on_course), without_plan),
        (Lateral::Vor, turning_back(on_radial), other_station),
        (
            Lateral::Localizer,
            turning_back(on_localizer),
            without_signal,
        ),
    ] {
        flier.fly(6.0);
        assert_eq!(flier.suite.afcs.lateral(), Some(lost));
        assert!(flier.roll_deg > 10.0, "{lost:?}: {}", flier.roll_deg);
        lose(&mut flier);
        flier.fly(0.1);
        assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Roll), "{lost:?}");
        let flashes = flashing(&flier).lost_lateral;
        assert_eq!(flashes.map(|lost| lost.mode), Some(lost));
        flier.fly(10.0);
        assert!(flier.roll_deg.abs() < 1.0, "{lost:?}: {}", flier.roll_deg);
    }
}

/// On the localizer, which the autopilot follows.
fn coupled() -> Flier {
    let mut flier = on_localizer();
    press_all(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation],
    );
    flier.fly(2.0);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Localizer));
    flier
}

/// It is let go with the command, before the next step, and is not taken again by itself.
#[test]
fn a_localizer_is_let_go_by_each_change_of_the_frequency_in_use() {
    let [first, second] = [TunerId::Nav(0), TunerId::Nav(1)];
    let change = |commands: &[RadioCommand]| {
        let mut flier = coupled();
        for command in commands {
            assert_eq!(flier.ask(Command::Radio(command.clone())), Ok(()));
        }
        let at_once = flier.suite.afcs.lateral();
        flier.fly(5.0);
        [at_once, flier.suite.afcs.lateral()]
    };
    for commands in [
        &[RadioCommand::Swap(first)][..],
        &[RadioCommand::Swap(first), RadioCommand::Swap(first)],
        &[RadioCommand::Active(first, LOCALIZER_KHZ)],
    ] {
        assert_eq!(change(commands), [Some(Lateral::Roll); 2], "{commands:?}");
    }
    for command in [
        RadioCommand::Standby(first, 113_000),
        RadioCommand::Volume(first, 0.2),
        RadioCommand::Swap(second),
        RadioCommand::Active(second, LOCALIZER_KHZ),
    ] {
        let kept = change(core::slice::from_ref(&command));
        assert_eq!(kept, [Some(Lateral::Localizer); 2], "{command:?}");
    }
}

/// A radio that falls silent for a single step ends the course too. A radial is taken again by
/// itself, a localizer is not.
#[test]
fn a_radio_that_is_heard_again_gives_back_a_radial_and_no_localizer() {
    for failure in ["nav1-power", "radio1-link"] {
        for (start, followed, waits) in [
            (on_localizer as fn() -> Flier, Lateral::Localizer, false),
            (on_radial, Lateral::Vor, true),
        ] {
            let mut flier = start();
            press_all(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
            flier.fly(2.0);
            assert_eq!(flier.suite.afcs.lateral(), Some(followed));
            assert!(flier.failures.switch(failure, true));
            flier.fly(crate::demo::STEP_S);
            let afcs = &flier.suite.afcs;
            assert_eq!(
                afcs.lateral(),
                Some(Lateral::Roll),
                "{failure} {followed:?}"
            );
            assert_eq!(afcs.lateral_armed(), waits.then_some(followed), "{failure}");
            assert!(flier.failures.switch(failure, false));
            flier.fly(5.0);
            let back = if waits { followed } else { Lateral::Roll };
            assert_eq!(flier.suite.afcs.lateral(), Some(back), "{failure}");
            assert!(flier.suite.afcs.is_engaged(), "{failure}");
        }
    }
}
