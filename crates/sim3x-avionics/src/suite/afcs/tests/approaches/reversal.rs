//! A hold instead of a procedure turn right at the final approach fix: flown as it is published,
//! or passed by a crew that has met the final course already.

use super::*;
use crate::command::NavCommand;
use crate::refusal::{PlanRefusal, Refusal};

/// From the side to the hold, well off the final course.
const ASIDE: [f64; 3] = [309.0, 18.0, 140.0];

fn tune(flier: &mut Flier) {
    let tuned = RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ);
    flier.send(Command::Radio(tuned));
}

fn show_localizer(flier: &mut Flier) {
    let source = NavCommand::Source(NavSource::Vloc(0));
    flier.send(Command::Nav(source));
}

/// On the way in along the hold's straight line, with the localizer in scale.
fn is_inbound(flier: &Flier) -> bool {
    let is_there = |right: f64| right.abs() < 0.5;
    let received = flier.suite.nav.ahead.or(Some(flier.suite.nav.cdi));
    let is_led = received.and_then(|cdi| cdi.right).is_some_and(is_there);
    is_led && leg(flier) == "HF FINAL" && wrap_180(flier.heading_true - 90.0).abs() < 20.0
}

fn missed_from_the_runway(flier: &mut Flier, told: &str) {
    press(flier, AfcsKey::TakeoffGoAround);
    climb(flier);
    let behind = |f: &Flier| f.suite.fms.leg.as_ref().unwrap().to.role().is_missed();
    flown(flier, 60.0, behind);
    press(flier, AfcsKey::Navigation);
    let seen = flown(flier, 1_000.0, |f| {
        assert_eq!(f.suite.nav.source, NavSource::Gps, "{told}");
        f.suite.fms.navigator.flown.is_holding()
    });
    assert_eq!(legs(&seen), ["CA", "DF FINAL", "HM FINAL"], "{told}");
}

/// The needle stays on the plan until the hold has been flown round, and the plan goes on to
/// the runway behind it.
#[test]
fn a_hold_at_the_final_approach_fix_is_flown_before_the_localizer_leads_down() {
    for wind in WINDS {
        let told = format!("{wind:?}");
        let mut flier = begun("I09X", "ASIDE", ASIDE, wind);
        tune(&mut flier);
        press(&mut flier, AfcsKey::Approach);
        let mut seen = flown(&mut flier, 1_500.0, |f| {
            let is_out = leg(f) != "HF FINAL" || !is_inbound(f);
            assert!(!is_out || f.suite.nav.source == NavSource::Gps || flying_in(f));
            is_inbound(f)
        });
        assert!(flier.suite.fms.navigator.flown.is_holding(), "{told}");
        // The crew shows the localizer where it does not come by itself.
        show_localizer(&mut flier);
        let is_led_down = |f: &Flier| {
            let afcs = &f.suite.afcs;
            (afcs.lateral(), afcs.vertical())
                == (Some(Lateral::Localizer), Some(Vertical::Glideslope))
        };
        seen.extend(flown(&mut flier, 300.0, is_led_down));
        flier.thrust -= 1.0;
        let low = |f: &Flier| f.altitude_ft < FIELD_FT + 250.0;
        seen.extend(flown(&mut flier, 400.0, low));
        let mut legs = legs(&seen);
        legs.dedup();
        assert_eq!(
            legs,
            ["TF ASIDE", "TF FINAL", "HF FINAL", "CF RW09"],
            "{told}"
        );
        assert!(flier.at.about(FIELD, 90.0).across_nm.abs() < 0.03, "{told}");
        missed_from_the_runway(&mut flier, &told);
    }
}

/// The turn inbound of the hold has begun.
fn flying_in(flier: &Flier) -> bool {
    flier.suite.fms.navigator.flown.is_turning_back()
}

/// A crew that is on the final course already flies on down it. The plan does not wait at the
/// course reversal that is not flown.
#[test]
fn the_plan_follows_a_crew_that_flies_down_the_final_course_without_the_reversal() {
    let ways: [(&str, &str, usize, &[&str]); 3] = [
        ("I09X", "ASIDE", 1, &["TF FINAL", "HF FINAL", "CF RW09"]),
        ("I09Y", "FINAL", 1, &["PI FINAL", "TF STEPD", "TF RW09"]),
        (
            "I09Y",
            "INTER",
            1,
            &["HF INTER", "CF FINAL", "TF STEPD", "TF RW09"],
        ),
    ];
    for (key, transition, index, expected) in ways {
        let mut flier = begun(key, transition, [270.0, 14.0, 90.0], [0.0, 0.0]);
        tune(&mut flier);
        let activate = at_navigator(PlanCommand::ActivateLeg(index));
        flier.ask(activate).unwrap();
        show_localizer(&mut flier);
        flier.fly(0.2);
        press(&mut flier, AfcsKey::Approach);
        let seen = flown(&mut flier, 900.0, at_missed_point);
        assert_eq!(legs(&seen), expected, "{key} {transition}");
        assert_eq!(flier.suite.nav.source, NavSource::Vloc(0));
    }
}

/// By satellite the hold is flown at the terminal scale until the turn inbound, and the
/// glidepath leads down from the fix.
#[test]
fn a_satellite_approach_goes_on_behind_a_hold_at_its_final_approach_fix() {
    for wind in WINDS {
        let told = format!("{wind:?}");
        let mut flier = begun("R09X", "ASIDE", ASIDE, wind);
        press(&mut flier, AfcsKey::Approach);
        let seen = flown(&mut flier, 2_000.0, |f| {
            let phase = f.suite.fms.phase_label();
            let is_out = leg(f) != "HF FINAL" || !flying_in(f);
            assert!(
                !is_out || leg(f) == "CF RW09" || phase == "TERM",
                "{told}: {phase}"
            );
            f.suite.afcs.vertical() == Some(Vertical::Glidepath) || at_missed_point(f)
        });
        assert_eq!(
            flier.suite.afcs.vertical(),
            Some(Vertical::Glidepath),
            "{told}"
        );
        assert_eq!(seen[0].leg, "TF ASIDE");
        assert_eq!(seen[2].leg, "HF FINAL");
        flown(&mut flier, 600.0, at_missed_point);
        missed_from_the_runway(&mut flier, &told);
    }
}

/// Vectors lead past the hold: the crew comes in on the final course already.
#[test]
fn vectors_to_the_final_course_leave_the_hold_out() {
    for key in ["I09X", "R09X"] {
        let mut flier = begun(key, "ASIDE", [270.0, 14.0, 90.0], [0.0, 0.0]);
        flier
            .ask(at_navigator(PlanCommand::VectorsToFinal))
            .unwrap();
        let seen = flown(&mut flier, 900.0, at_missed_point);
        assert_eq!(legs(&seen), ["TF FINAL", "CF RW09"], "{key}");
    }
}

/// The crew is asked about a hold it need not fly as the approach is activated. The answer
/// stays: activated again, the approach still has none.
#[test]
fn a_hold_the_crew_leaves_out_is_not_flown() {
    let ways: [(&str, &str, [f64; 3], &[&str]); 3] = [
        ("I09X", "ASIDE", ASIDE, &["TF ASIDE", "TF FINAL", "CF RW09"]),
        ("R09X", "ASIDE", ASIDE, &["TF ASIDE", "TF FINAL", "CF RW09"]),
        (
            "R09Y",
            "INTER",
            [270.0, 18.0, 90.0],
            &["TF INTER", "CF FINAL", "TF STEPD", "TF RW09"],
        ),
    ];
    for (key, transition, from, expected) in ways {
        let mut flier = begun(key, transition, from, [0.0, 0.0]);
        let told = format!("{key} {transition}");
        let ahead = |flier: &Flier| flier.suite.fms.navigator.flown.hold_ahead().is_some();
        assert!(ahead(&flier), "{told}");
        flier.ask(at_navigator(PlanCommand::SkipHold)).unwrap();
        assert!(!ahead(&flier), "{told}");
        flier.fly(5.0);
        flier
            .ask(at_navigator(PlanCommand::ActivateApproach))
            .unwrap();
        let seen = flown(&mut flier, 1_500.0, at_missed_point);
        assert_eq!(legs(&seen), expected, "{told}");
        assert_eq!(
            flier.suite.fms.phase_name(),
            if key == "I09X" { "APR" } else { "LPV" }
        );
    }
}

/// On the way to the hold itself, which the crew has activated, the fix is flown to all the
/// same. Once it is begun it is left like any other hold.
#[test]
fn a_hold_is_left_out_until_it_is_begun() {
    let on_the_way = || {
        let mut flier = begun("I09X", "ASIDE", [270.0, 14.0, 90.0], [0.0, 0.0]);
        let hold = PlanCommand::ActivateLeg(2);
        flier.ask(at_navigator(hold)).unwrap();
        flier.fly(1.0);
        flier
    };
    let mut flier = on_the_way();
    flier.ask(at_navigator(PlanCommand::SkipHold)).unwrap();
    let seen = flown(&mut flier, 900.0, at_missed_point);
    assert_eq!(legs(&seen), ["TF FINAL", "CF RW09"]);
    let mut flier = on_the_way();
    flown(&mut flier, 600.0, |f| {
        f.suite.fms.navigator.flown.is_holding()
    });
    let refused = Err(Refusal::Plan(PlanRefusal::NoHoldAhead));
    assert_eq!(flier.ask(at_navigator(PlanCommand::SkipHold)), refused);
}
