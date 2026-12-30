//! When there is a descent to fly: the lines of the note about vertical navigation in the
//! autopilot's supplement (section 4), each for the key, for a descent that is armed and for
//! one that is flown.

use super::super::flashing;
use super::*;
use crate::navdata::NavPoint;
use crate::refusal::{DirectorRefusal, Refusal};
use crate::sensed::NavGuidance;
use crate::suite::fms::PlanSource;

/// A line of the note.
struct Line {
    name: &'static str,
    /// Level before the start of a descent to this altitude, with nothing armed.
    from: fn(f64) -> Flier,
    /// What there is no descent with.
    happens: fn(&mut Flier),
    refuses: Refusal,
}

const KEY: Command = Command::Afcs(AfcsKey::Descent);

/// Level on a heading before the descent of the display's own plan, which goes with any
/// lateral mode.
fn own_descent(to_ft: f64) -> Flier {
    let mut flier = descent(1_500.0);
    flier.send(Command::Plan(PlanCommand::Source(PlanSource::Internal)));
    descend_to(&mut flier, "BRAVO", to_ft);
    flier.send(Command::Select(Select::HeadingToCurrent));
    // The first key takes off the descent that is armed.
    press(&mut flier, &[AfcsKey::Descent, AfcsKey::Heading]);
    flier.fly(0.2);
    flier
}

/// The same before that of the navigator's plan, on whose course it is flown.
fn descent_of_the_navigator(to_ft: f64) -> Flier {
    let mut flier = descent(1_500.0);
    descend_to(&mut flier, "BRAVO", to_ft);
    // The first key takes off the descent that is armed.
    press(&mut flier, &[AfcsKey::Descent]);
    flier.fly(0.2);
    flier
}

fn reckon(flier: &mut Flier) {
    flier.fault = |sensed| sensed.navigator.dead_reckoning = true;
    flier.fly(0.1);
}

fn fly_beside_the_plan(flier: &mut Flier) {
    flier.fault = |sensed| sensed.navigator.parallel_track = true;
    flier.fly(0.1);
}

fn hold_course(flier: &mut Flier) {
    flier.send(Command::Plan(PlanCommand::Obs(Some(101.0))));
    flier.fly(0.1);
}

fn follow_a_receiver(flier: &mut Flier) {
    tune(flier, VOR_KHZ);
    choose(flier, NavSource::Vloc(0));
    flier.fly(0.1);
}

fn land(flier: &mut Flier) {
    flier.fault = |sensed| sensed.on_ground = true;
    flier.fly(0.1);
}

fn pass_the_final_fix(flier: &mut Flier) {
    let past = |f: &Flier| f.suite.fms.past_final_fix();
    assert!(!past(flier));
    assert!(flier.fly_until(1_500.0, past));
    flier.fly(0.1);
}

fn cancel(flier: &mut Flier) {
    flier.send(Command::Vnav(VnavCommand::Set(None)));
    flier.fly(0.1);
}

const NOTE: [Line; 7] = [
    Line {
        name: "the source is not GPS",
        from: own_descent,
        happens: follow_a_receiver,
        refuses: Refusal::Director(DirectorRefusal::SourceNotGps),
    },
    Line {
        name: "no waypoint with an altitude",
        from: own_descent,
        happens: cancel,
        refuses: Refusal::NoVerticalProfile,
    },
    Line {
        name: "a course is held",
        from: own_descent,
        happens: hold_course,
        refuses: Refusal::Director(DirectorRefusal::CourseHeld),
    },
    Line {
        name: "on the ground",
        from: own_descent,
        happens: land,
        refuses: Refusal::Director(DirectorRefusal::OnGround),
    },
    Line {
        name: "between the final approach fix and the missed approach point",
        from: to_the_runway,
        happens: pass_the_final_fix,
        refuses: Refusal::Director(DirectorRefusal::PastFinalFix),
    },
    Line {
        name: "the navigator reckons its position",
        from: descent_of_the_navigator,
        happens: reckon,
        refuses: Refusal::Director(DirectorRefusal::DeadReckoning),
    },
    Line {
        name: "a parallel track is flown",
        from: descent_of_the_navigator,
        happens: fly_beside_the_plan,
        refuses: Refusal::Director(DirectorRefusal::ParallelTrack),
    },
];

fn descent_armed(flier: &Flier) -> bool {
    flier.suite.afcs.vertical_armed().descent
}

fn loss_flashes(flier: &Flier) -> bool {
    let lost = flashing(flier).lost_vertical;
    lost.is_some_and(|lost| lost.mode == Vertical::Descent)
}

#[test]
fn no_descent_is_armed_against_the_note() {
    for line in NOTE {
        let mut flier = (line.from)(3_000.0);
        assert!(!descent_armed(&flier), "{}", line.name);
        (line.happens)(&mut flier);
        assert_eq!(flier.ask(KEY), Err(line.refuses), "{}", line.name);
        assert!(!descent_armed(&flier), "{}", line.name);
    }
}

/// Where the display flies by its own plan, how the navigator finds its way is nothing to it.
#[test]
fn a_descent_of_the_display_does_not_ask_how_the_navigator_flies() {
    for happens in [reckon, fly_beside_the_plan] {
        let mut flier = own_descent(3_000.0);
        happens(&mut flier);
        assert_eq!(flier.ask(KEY), Ok(()));
        assert!(descent_armed(&flier));
    }
}

/// The descent begins only after the final approach fix here, so it is still armed there.
#[test]
fn an_armed_descent_ends_with_the_first_line_of_the_note() {
    for line in NOTE {
        let mut flier = (line.from)(3_000.0);
        flier.send(KEY);
        flier.fly(0.1);
        assert!(descent_armed(&flier), "{}", line.name);
        (line.happens)(&mut flier);
        assert!(!descent_armed(&flier), "{}", line.name);
        assert!(loss_flashes(&flier), "{}", line.name);
    }
}

/// The pitch is held then, and the selected altitude is captured on the way down. The
/// descent begins before the final approach fix here.
#[test]
fn a_descent_being_flown_ends_with_the_first_line_of_the_note() {
    for line in NOTE {
        let mut flier = (line.from)(2_000.0);
        flier.send(KEY);
        until_vertical(&mut flier, 1_500.0, Vertical::Descent);
        assert_eq!(
            flier.suite.afcs.vertical(),
            Some(Vertical::Descent),
            "{}",
            line.name
        );
        (line.happens)(&mut flier);
        let afcs = &flier.suite.afcs;
        assert_eq!(afcs.vertical(), Some(Vertical::Pitch), "{}", line.name);
        assert_eq!(
            afcs.vertical_armed().altitude,
            Some(Vertical::SelectedCapture),
            "{}",
            line.name
        );
        assert!(!descent_armed(&flier), "{}", line.name);
        assert!(loss_flashes(&flier), "{}", line.name);
    }
}

#[test]
fn no_descent_is_armed_on_the_path_of_an_approach() {
    let mut flier = descent_to("R09");
    flier.altitude_ft = 2_000.0;
    flier.fly(0.1);
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Approach],
    );
    until_vertical(&mut flier, 1_500.0, Vertical::Glidepath);
    assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Glidepath));
    let refused = Refusal::Director(DirectorRefusal::OnApproachPath);
    assert_eq!(flier.ask(KEY), Err(refused));
}

/// The needle changes to the localizer by itself, some way beside the course, so that the
/// satellite course is flown on. The descent has lost its source all the same.
#[test]
fn a_descent_ends_when_the_needle_changes_to_the_localizer_by_itself() {
    let mut flier = descent_to("I09");
    descend_to(&mut flier, "FINAL", 2_000.0);
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation],
    );
    flier.send(KEY);
    until_vertical(&mut flier, 1_500.0, Vertical::Descent);
    flier.fault = |sensed| {
        if let Some(signal) = &mut sensed.nav[0]
            && let NavGuidance::Localizer { right_deg, .. } = &mut signal.guidance
        {
            *right_deg = 2.4;
        }
    };
    assert_eq!(status_box(&flier), "AP | GPS | VNAV* [ALTV]");
    assert!(flier.fly_until(1_500.0, |f| f.suite.nav.source != NavSource::Gps));
    flier.fly(0.1);
    assert_eq!(status_box(&flier), "AP | [LOC] GPS | VNAV! PIT [ALTS]");
}

/// On that descent with `selected_ft` in the altitude window.
fn flown(selected_ft: f64) -> Flier {
    let mut flier = descent(selected_ft);
    until_vertical(&mut flier, 1_200.0, Vertical::Descent);
    flier.thrust -= 0.8;
    flier.fly(15.0);
    flier
}

const SELECT_LOWER: &str = "VNAV Unavailable - Select altitude for descent";

fn told_to_select_lower(flier: &Flier) -> bool {
    let mut messages = flier.suite.alerts.messages.iter();
    messages.any(|message| message.text == SELECT_LOWER)
}

#[test]
fn the_altitude_armed_is_the_higher_one_and_the_selected_one_where_both_are_the_same() {
    check(&[
        row(
            "below the target",
            313,
            || flown(1_500.0),
            |_| {},
            "AP | GPS | VNAV [ALTV]",
        ),
        row(
            "at the target",
            313,
            || flown(2_000.0),
            |_| {},
            "AP | GPS | VNAV [ALTS]",
        ),
        row(
            "above the target",
            313,
            || flown(3_500.0),
            |_| {},
            "AP | GPS | VNAV [ALTS]",
        ),
        row(
            "at the target, armed in pitch hold",
            313,
            || descent(2_000.0),
            |f| press(f, &[AfcsKey::Altitude]),
            "AP | GPS | PIT [ALTS] [VNAV]",
        ),
        row(
            "at the target, and reached",
            314,
            || flown(2_000.0),
            |f| until_vertical(f, 700.0, Vertical::Altitude),
            "AP | GPS | ALT*",
        ),
    ]);
}

/// The supplement asks for a Selected Altitude below the aircraft, or there is no vertical
/// navigation. The crew can mend that, so the descent stays armed.
#[test]
fn a_selected_altitude_above_the_aircraft_stops_a_descent_until_one_below_is_selected() {
    let mut flier = flown(1_500.0);
    assert!(!told_to_select_lower(&flier));
    select_altitude(&mut flier, 9_000.0);
    flier.fly(0.1);
    assert_eq!(status_box(&flier), "AP | GPS | VNAV! PIT [ALTS] [VNAV]");
    assert!(told_to_select_lower(&flier));
    select_altitude(&mut flier, 1_500.0);
    flier.fly(0.1);
    assert_eq!(status_box(&flier), "AP | GPS | VNAV* [ALTV]");
    flier.fly(1.0);
    assert!(!told_to_select_lower(&flier));
}

/// The external navigator gives no vertical path while the aircraft does not fly along its
/// plan. The descent waits for it, and nothing can be armed meanwhile.
#[test]
fn a_descent_waits_while_the_navigator_gives_no_path() {
    let mut flier = flown(1_500.0);
    let off_course = |flier: &mut Flier| {
        flier.heading_true = 170.0;
        flier.fly(0.1);
    };
    off_course(&mut flier);
    assert_eq!(status_box(&flier), "AP | GPS | VNAV! PIT [ALTS] [VNAV]");
    press(&mut flier, &[AfcsKey::Descent]);
    assert!(!descent_armed(&flier));
    let refused = Refusal::Director(DirectorRefusal::NoVerticalPath);
    assert_eq!(flier.ask(KEY), Err(refused));
    let mut flier = flown(1_500.0);
    off_course(&mut flier);
    until_vertical(&mut flier, 120.0, Vertical::Descent);
    assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Descent));
}

/// The turn at a corner of the plan is part of the way, so the track is not off its course.
#[test]
fn a_descent_goes_on_round_the_corners_of_the_plan() {
    for corner_deg in [90.0, 120.0, -90.0, -120.0] {
        let mut flier = Flier::at(270.0, 34.0, 90.0);
        flier.altitude_ft = 5_000.0;
        let corner = flier.at.moved(90.0, 14.0);
        let beyond = corner.moved(90.0 + corner_deg, 8.0);
        let places = [("ALPHA", flier.at), ("CORNR", corner), ("BRAVO", beyond)];
        for (ident, at) in places {
            let point = Box::new(NavPoint::new(
                crate::demo::called(ident),
                PointKind::Fix,
                at,
            ));
            let insert = PlanEdit::Insert(usize::MAX, point);
            flier.send(Command::Plan(PlanCommand::Edit(insert)));
        }
        flier.send(Command::Plan(PlanCommand::ActivateLeg(1)));
        descend_to(&mut flier, "BRAVO", 1_500.0);
        select_altitude(&mut flier, 1_000.0);
        flier.fly(0.2);
        press(
            &mut flier,
            &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude],
        );
        flier.send(KEY);
        until_vertical(&mut flier, 600.0, Vertical::Descent);
        flier.thrust -= 0.8;
        let leg = |f: &Flier| f.suite.fms.leg.as_ref().unwrap().to.ident().to_owned();
        assert_eq!(leg(&flier), "CORNR", "{corner_deg}");
        while leg(&flier) == "CORNR" || flier.suite.fms.guidance.unwrap().ahead_nm > Some(4.0) {
            flier.fly(0.2);
            assert_eq!(flier.suite.vnav.limit, None, "{corner_deg}");
            assert_eq!(
                flier.suite.afcs.vertical(),
                Some(Vertical::Descent),
                "{corner_deg}"
            );
        }
    }
}

/// Told a minute before the start, when the crew can still do it in time, and until it is
/// done. A selected altitude less than 75 feet below does not let the descent begin either.
#[test]
fn the_crew_is_told_to_select_an_altitude_a_minute_before_the_descent() {
    for selected_ft in [6_000.0, 5_000.0, 4_940.0] {
        let mut flier = descent(selected_ft);
        let to_descent = |f: &Flier| f.suite.vnav.path.and_then(|path| path.to_descent_s);
        assert!(to_descent(&flier).is_some_and(|left_s| left_s > 65.0));
        while let Some(left_s) = to_descent(&flier) {
            assert!(!told_to_select_lower(&flier), "{left_s} s before");
            flier.fly(0.5);
        }
        flier.fly(0.5);
        let above_ft = flier.suite.vnav.path.unwrap().above_ft.unwrap();
        assert!(
            above_ft < -300.0,
            "a minute at 500 feet per minute: {above_ft}"
        );
        assert!(told_to_select_lower(&flier), "{selected_ft}");
        flier.fly(20.0);
        assert!(told_to_select_lower(&flier), "{selected_ft}");
        select_altitude(&mut flier, 4_900.0);
        flier.fly(0.5);
        assert!(!told_to_select_lower(&flier), "{selected_ft}");
    }
}

#[test]
fn the_crew_is_not_told_of_an_altitude_for_a_descent_that_nobody_armed() {
    let mut flier = descent(6_000.0);
    press(&mut flier, &[AfcsKey::Descent]);
    for _ in 0..600 {
        flier.fly(1.0);
        assert!(!told_to_select_lower(&flier));
    }
    let begun = |f: &Flier| {
        f.suite
            .vnav
            .path
            .is_some_and(|path| path.above_ft.is_some())
    };
    assert!(begun(&flier));
}
