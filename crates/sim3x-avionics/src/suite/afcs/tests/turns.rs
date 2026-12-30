//! How fast and how steeply the lateral modes turn, and which way.

use super::table::{at_localizer, descent_to, on_course, on_radial, press};
use super::*;
use crate::suite::fms::{FlightPhase, PlanSource};

/// The fastest turn in `seconds`, degrees per second, and the steepest bank.
fn fastest_turn(flier: &mut Flier, seconds: u32) -> (f64, f64) {
    let (mut fastest, mut steepest) = (0.0_f64, 0.0_f64);
    for _ in 0..seconds {
        let before = flier.heading_true;
        flier.fly(1.0);
        fastest = fastest.max(wrap_180(flier.heading_true - before).abs());
        steepest = steepest.max(flier.roll_deg.abs());
    }
    (fastest, steepest)
}

#[test]
fn receivers_and_bugs_are_followed_at_the_standard_rate() {
    let turned: fn(&mut Flier) = |f| f.send(Command::Select(Select::TurnHeading(150)));
    // Turned away from the course by the wind of a moment.
    let blown: fn(&mut Flier) = |f| f.heading_true -= 80.0;
    type Case = (
        &'static str,
        fn() -> Flier,
        &'static [AfcsKey],
        fn(&mut Flier),
    );
    let cases: [Case; 5] = [
        ("heading", on_course, &[AfcsKey::Heading], turned),
        ("track", on_course, &[AfcsKey::Track], turned),
        ("VOR", on_radial, &[AfcsKey::Navigation], blown),
        (
            "LOC",
            || at_localizer(270.0, 9.0, 90.0),
            &[AfcsKey::Navigation],
            blown,
        ),
        (
            "BC",
            || at_localizer(270.0, 9.0, 270.0),
            &[AfcsKey::Navigation],
            blown,
        ),
    ];
    for (name, from, keys, turn) in cases {
        for tas_kt in [90.0, 130.0] {
            let mut flier = from();
            flier.tas_kt = tas_kt;
            flier.trim_for(tas_kt);
            flier.send(Command::Select(Select::HeadingToCurrent));
            press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Altitude]);
            press(&mut flier, keys);
            turn(&mut flier);
            let (fastest, _) = fastest_turn(&mut flier, 25);
            assert!(
                (2.7..3.15).contains(&fastest),
                "p. 318, {name} at {tas_kt} kt turns {fastest} degrees a second"
            );
        }
    }
}

/// The steepest bank back to the course that is followed, blown off it by the wind.
fn steepest_bank(mut flier: Flier) -> f64 {
    flier.tas_kt = 80.0;
    flier.trim_for(80.0);
    flier.fly(0.1);
    flier.heading_true -= 80.0;
    fastest_turn(&mut flier, 12).1
}

#[test]
fn the_plan_of_a_navigator_is_followed_by_bank() {
    let following = |mut flier: Flier, source: PlanSource| {
        // Another source is followed only after its key is pressed again (p. 322).
        flier.send(Command::Plan(PlanCommand::Source(source)));
        press(
            &mut flier,
            &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation],
        );
        flier
    };
    let en_route = steepest_bank(following(on_course(), PlanSource::Navigator));
    assert!((en_route - 25.0).abs() < 0.3, "{en_route}");
    let mut arriving = following(descent_to("R09"), PlanSource::Navigator);
    let final_approach = |f: &Flier| {
        let way = f.suite.fms.guidance;
        f.suite.fms.past_final_fix() && way.is_some_and(|way| way.phase == FlightPhase::Approach)
    };
    assert!(arriving.fly_until(1_500.0, final_approach));
    let approaching = steepest_bank(arriving);
    assert!((approaching - 25.0).abs() < 0.3, "{approaching}");
    // At eighty knots a standard-rate turn takes about twelve degrees.
    let own = steepest_bank(following(on_course(), PlanSource::Internal));
    assert!((own - 12.4).abs() < 0.8, "p. 318, {own}");
}

#[test]
fn a_bug_turned_nearly_round_is_followed_the_other_way() {
    for (clicks, right) in [(200, true), (320, true), (340, false), (-340, true)] {
        let mut flier = on_course();
        flier.send(Command::Select(Select::HeadingToCurrent));
        press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Heading]);
        flier.send(Command::Select(Select::TurnHeading(clicks)));
        flier.fly(5.0);
        assert_eq!(flier.roll_deg > 0.0, right, "p. 320, {clicks} at once");
        assert!(flier.roll_deg.abs() > 5.0, "{clicks}: {}", flier.roll_deg);
    }
}

#[test]
fn a_course_is_met_at_an_angle_of_45_degrees() {
    let mut flier = on_course();
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation],
    );
    // Set down four miles beside the course.
    flier.at = flier.at.moved(0.0, 4.0);
    flier.fly(25.0);
    for _ in 0..20 {
        flier.fly(2.0);
        let way = flier.suite.fms.guidance.unwrap();
        assert!(way.across_nm.unwrap().abs() > 1.0, "still far off: {way:?}");
        let off = wrap_180(flier.heading_true - way.shown_deg).abs();
        assert!((off - 45.0).abs() < 2.0, "p. 321, {off}");
    }
    assert!(flier.fly_until(300.0, |f| {
        let way = f.suite.fms.guidance.unwrap();
        way.across_nm.unwrap().abs() < 0.03
    }));
}
