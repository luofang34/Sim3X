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
    press_all(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Nav]);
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
        assert_eq!(flier.suite.afcs.lateral, lost);
        assert!(flier.roll_deg > 10.0, "{lost:?}: {}", flier.roll_deg);
        lose(&mut flier);
        flier.fly(0.1);
        assert_eq!(flier.suite.afcs.lateral, Lateral::Roll, "{lost:?}");
        let flashes = flier.suite.afcs.flashing.lost_lateral;
        assert_eq!(flashes.map(|(mode, _)| mode), Some(lost));
        flier.fly(10.0);
        assert!(flier.roll_deg.abs() < 1.0, "{lost:?}: {}", flier.roll_deg);
    }
}
