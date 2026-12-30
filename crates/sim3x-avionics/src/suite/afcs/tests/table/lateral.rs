//! Courses captured, followed and lost, and what a change of the source does.

use super::*;
use crate::refusal::DirectorRefusal;

fn nav(flier: &mut Flier) {
    press(flier, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
}

#[test]
fn a_course_is_followed_until_its_source_is_gone() {
    check(&[
        row(
            "armed course met",
            321,
            beside_course,
            |f| {
                nav(f);
                press(f, &[AfcsKey::Heading]);
                f.send(Command::Select(Select::Heading(140.0)));
                until_lateral(f, 600.0, Lateral::Gps);
            },
            "AP | GPS* | PIT [ALTS]",
        ),
        row(
            "position lost",
            323,
            on_course,
            |f| {
                nav(f);
                f.gps = false;
                f.fly(0.1);
            },
            "AP | GPS! ROL | PIT [ALTS]",
        ),
        row(
            "navigation again after the loss",
            303,
            on_course,
            |f| {
                nav(f);
                f.gps = false;
                f.fly(0.5);
                f.gps = true;
                f.fly(0.5);
                press(f, &[AfcsKey::Navigation]);
                f.fly(0.1);
            },
            "AP | GPS | PIT [ALTS]",
        ),
        row(
            "plan deleted",
            323,
            on_course,
            |f| {
                nav(f);
                f.send(Command::Plan(PlanCommand::Clear));
                f.fly(0.1);
            },
            "AP | GPS! ROL | PIT [ALTS]",
        ),
        row(
            "source changed by hand",
            322,
            on_course,
            |f| {
                nav(f);
                choose(f, NavSource::Vloc(0));
                f.fly(0.1);
            },
            "AP | GPS! ROL | PIT [ALTS]",
        ),
    ]);
}

#[test]
fn a_lost_course_is_armed_again_from_beside_it() {
    check(&[row(
        "navigation again more than a dot beside the course",
        303,
        on_course,
        |f| {
            nav(f);
            f.gps = false;
            f.fly(0.5);
            f.gps = true;
            f.at = f.at.moved(0.0, 4.0);
            f.fly(0.5);
            assert_eq!(status_box(f), "AP | GPS! ROL | PIT [ALTS]");
            press(f, &[AfcsKey::Navigation]);
            f.fly(0.1);
        },
        "AP | [GPS] ROL | PIT [ALTS]",
    )]);
}

#[test]
fn a_station_is_followed_until_it_is_gone() {
    check(&[
        row(
            "on the radial",
            321,
            on_radial,
            nav,
            "AP | VOR | PIT [ALTS]",
        ),
        row(
            "beside the radial",
            321,
            on_radial,
            |f| {
                f.send(Command::Select(Select::TurnCourse(9)));
                nav(f);
            },
            "AP | [VOR] ROL | PIT [ALTS]",
        ),
        row(
            "signal lost",
            323,
            on_radial,
            |f| {
                nav(f);
                f.fault = |sensed| sensed.nav = [None, None];
                f.fly(0.1);
            },
            "AP | [VOR] VOR! ROL | PIT [ALTS]",
        ),
        row(
            "signal back",
            323,
            on_radial,
            |f| {
                nav(f);
                f.fault = |sensed| sensed.nav = [None, None];
                f.fly(2.0);
                f.fault = |_| {};
                f.fly(0.1);
            },
            "AP | VOR* | PIT [ALTS]",
        ),
    ]);
}

#[test]
fn another_station_is_a_course_of_its_own() {
    check(&[
        row(
            "another station tuned",
            322,
            on_radial,
            |f| {
                nav(f);
                tune(f, 113_000);
                f.fly(0.1);
            },
            "AP | [VOR] VOR! ROL | PIT [ALTS]",
        ),
        row(
            "the other receiver chosen, which hears a station",
            322,
            on_radial,
            |f| {
                nav(f);
                let other = TunerId::Nav(1);
                f.send(Command::Radio(RadioCommand::Active(other, VOR_KHZ)));
                f.fly(0.1);
                choose(f, NavSource::Vloc(1));
                assert!(f.suite.nav.cdi.is_guided());
                f.fly(0.1);
            },
            "AP | VOR! ROL | PIT [ALTS]",
        ),
        row(
            "satellites chosen",
            322,
            on_radial,
            |f| {
                nav(f);
                choose(f, NavSource::Gps);
                f.fly(0.1);
            },
            "AP | VOR! ROL | PIT [ALTS]",
        ),
        row(
            "position lost",
            325,
            on_radial,
            |f| {
                nav(f);
                f.gps = false;
                f.fly(0.1);
            },
            "AP | [VOR] VOR! ROL | PIT [ALTS]",
        ),
    ]);
}

#[test]
fn heading_and_track_need_a_heading_and_a_track() {
    check(&[
        row(
            "heading lost",
            303,
            cruise,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Heading]);
                f.fault = |sensed| {
                    if let Some(attitude) = &mut sensed.attitude {
                        attitude.heading_deg = None;
                    }
                };
                f.fly(0.1);
            },
            "AP | HDG! ROL | PIT [ALTS]",
        ),
        row(
            "track lost",
            303,
            cruise,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Track]);
                f.gps = false;
                f.fly(0.1);
            },
            "AP | TRK! ROL | PIT [ALTS]",
        ),
        row(
            "ten seconds later",
            303,
            cruise,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Track]);
                f.gps = false;
                f.fly(10.5);
            },
            "AP | ROL | PIT [ALTS]",
        ),
    ]);
}

fn without_heading(flier: &mut Flier) {
    flier.fault = |sensed| {
        if let Some(attitude) = &mut sensed.attitude {
            attitude.heading_deg = None;
        }
    };
    flier.fly(0.1);
}

/// The key of the mode is the pilot's answer, whether it can do more or not.
#[test]
fn the_key_of_a_lost_lateral_mode_ends_its_flashing_with_nothing_to_follow() {
    check(&[
        row(
            "navigation without a position",
            303,
            on_course,
            |f| {
                nav(f);
                f.gps = false;
                f.fly(0.1);
                press(f, &[AfcsKey::Navigation]);
            },
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "heading without a heading",
            303,
            cruise,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Heading]);
                without_heading(f);
                press(f, &[AfcsKey::Heading]);
                f.fly(0.1);
            },
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "track without a track",
            303,
            cruise,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Track]);
                f.gps = false;
                f.fly(0.1);
                press(f, &[AfcsKey::Track]);
                f.fly(0.1);
            },
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "a key of another mode that cannot be flown either",
            303,
            on_course,
            |f| {
                nav(f);
                f.gps = false;
                f.fly(0.1);
                press(f, &[AfcsKey::Track]);
                f.fly(0.1);
            },
            "AP | GPS! ROL | PIT [ALTS]",
        ),
        row(
            "a course armed after a lost heading",
            303,
            beside_course,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Heading]);
                without_heading(f);
                press(f, &[AfcsKey::Navigation]);
            },
            "AP | [GPS] ROL | PIT [ALTS]",
        ),
    ]);
}

/// Flies a heading with the course of the source armed.
fn waiting(mut flier: Flier) -> Flier {
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Heading, AfcsKey::Navigation],
    );
    flier.fly(0.1);
    flier
}

#[test]
fn an_armed_course_goes_with_its_source() {
    check(&[
        row(
            "the plan deleted",
            323,
            || waiting(beside_course()),
            |f| {
                assert_eq!(status_box(f), "AP | [GPS] HDG | PIT [ALTS]");
                f.send(Command::Plan(PlanCommand::Clear));
                f.fly(0.1);
            },
            "AP | GPS! HDG | PIT [ALTS]",
        ),
        row(
            "position lost",
            323,
            || waiting(beside_course()),
            |f| {
                f.gps = false;
                f.fly(0.1);
            },
            "AP | GPS! HDG | PIT [ALTS]",
        ),
        row(
            "another source chosen",
            322,
            || waiting(at_localizer(278.0, 9.0, 130.0)),
            |f| {
                assert_eq!(status_box(f), "AP | [LOC] HDG | PIT [ALTS]");
                choose(f, NavSource::Vloc(1));
                f.fly(0.1);
            },
            "AP | LOC! HDG | PIT [ALTS]",
        ),
        row(
            "localizer lost",
            323,
            || waiting(at_localizer(278.0, 9.0, 130.0)),
            |f| {
                f.fault = |sensed| sensed.nav = [None, None];
                f.fly(0.1);
            },
            "AP | LOC! HDG | PIT [ALTS]",
        ),
        row(
            "back course armed",
            328,
            || waiting(at_localizer(278.0, 9.0, 230.0)),
            |_| {},
            "AP | [BC] HDG | PIT [ALTS]",
        ),
        row(
            "another mode ends the flashing",
            303,
            || waiting(beside_course()),
            |f| {
                f.gps = false;
                f.fly(0.1);
                press(f, &[AfcsKey::Heading]);
            },
            "AP | ROL | PIT [ALTS]",
        ),
    ]);
}

/// The key that has chosen the course of an approach takes it off again (190-02472-00, "AFCS
/// Controls" and "Flight Director Activation"). One chosen by the other key stays.
#[test]
fn the_approach_key_takes_off_the_course_it_has_chosen() {
    const APR: AfcsKey = AfcsKey::Approach;
    check(&[
        row(
            "on a station",
            296,
            on_radial,
            |f| {
                press(f, &[AfcsKey::Autopilot, APR]);
                f.fly(1.0);
                press(f, &[APR]);
            },
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "on a satellite course",
            296,
            on_course,
            |f| {
                press(f, &[AfcsKey::Autopilot, APR]);
                f.fly(1.0);
                press(f, &[APR]);
            },
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "while it is armed",
            296,
            beside_course,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Heading, APR]);
                f.fly(1.0);
                press(f, &[APR]);
            },
            "AP | HDG | PIT [ALTS]",
        ),
        row(
            "and a third time",
            296,
            on_radial,
            |f| press(f, &[AfcsKey::Autopilot, APR, APR, APR]),
            "AP | VOR | PIT [ALTS]",
        ),
        row(
            "chosen anew by the other key",
            301,
            on_radial,
            |f| {
                press(
                    f,
                    &[
                        AfcsKey::Autopilot,
                        APR,
                        AfcsKey::Navigation,
                        AfcsKey::Navigation,
                    ],
                );
                f.ask(Command::Afcs(APR)).ok();
            },
            "AP | VOR | PIT [ALTS]",
        ),
    ]);
    let mut flier = on_radial();
    press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
    let refused = Err(DirectorRefusal::NoPath.into());
    assert_eq!(flier.ask(Command::Afcs(APR)), refused);
}
