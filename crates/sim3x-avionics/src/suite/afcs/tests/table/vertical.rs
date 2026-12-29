//! Altitudes and descents captured, interrupted and given up.

use super::*;
use crate::suite::flight::FlightData;

/// Climbing through 3900 feet to 4000.
pub(super) fn capturing() -> Flier {
    let mut flier = cruise();
    select_altitude(&mut flier, 4_000.0);
    flier.thrust += 1.3;
    press(
        &mut flier,
        &[
            AfcsKey::Autopilot,
            AfcsKey::VerticalSpeed,
            AfcsKey::Wheel(8),
        ],
    );
    until_vertical(&mut flier, 200.0, Vertical::SelectedCapture);
    flier
}

#[test]
fn the_selected_altitude_is_captured() {
    check(&[
        row("nearing", 308, capturing, |_| {}, "AP | ROL | ALTS* [ALT]"),
        row(
            "within fifty feet",
            308,
            capturing,
            |f| until_vertical(f, 60.0, Vertical::Altitude),
            "AP | ROL | ALT*",
        ),
        row(
            "ten seconds later",
            308,
            capturing,
            |f| {
                until_vertical(f, 60.0, Vertical::Altitude);
                f.fly(10.5);
            },
            "AP | ROL | ALT",
        ),
        row(
            "another selected while capturing",
            309,
            capturing,
            |f| {
                select_altitude(f, 5_000.0);
                f.fly(0.1);
            },
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "altitude key while capturing",
            309,
            capturing,
            |f| {
                press(f, &[AfcsKey::Altitude]);
                f.fly(1.0);
            },
            "AP | ROL | ALT",
        ),
        row(
            "another selected while holding",
            309,
            cruise,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Altitude]);
                select_altitude(f, 3_000.0);
                f.fly(1.0);
            },
            "AP | ROL | ALT",
        ),
        row(
            "a mode begun at the altitude is not held to it",
            301,
            cruise,
            |f| {
                select_altitude(f, 3_000.0);
                press(f, &[AfcsKey::Autopilot, AfcsKey::VerticalSpeed]);
                f.fly(5.0);
            },
            "AP | ROL | VS [ALTS]",
        ),
    ]);
}

#[test]
fn leaving_the_altitude_and_coming_back_captures_it() {
    let mut flier = cruise();
    select_altitude(&mut flier, 3_000.0);
    press(
        &mut flier,
        &[
            AfcsKey::Autopilot,
            AfcsKey::VerticalSpeed,
            AfcsKey::Wheel(4),
        ],
    );
    flier.thrust += 0.6;
    assert!(flier.fly_until(60.0, |f| f.altitude_ft > 3_150.0));
    assert_eq!(status_box(&flier), "AP | ROL | VS [ALTS]");
    press(&mut flier, &[AfcsKey::Wheel(-10)]);
    until_vertical(&mut flier, 120.0, Vertical::SelectedCapture);
    assert_eq!(status_box(&flier), "AP | ROL | ALTS* [ALT]");
}

pub(super) fn descending() -> Flier {
    let mut flier = descent(1_500.0);
    until_vertical(&mut flier, 1_200.0, Vertical::Descent);
    flier.thrust -= 0.8;
    flier.fly(15.0);
    flier
}

#[test]
fn a_descent_is_captured_and_levels_off() {
    check(&[
        row(
            "armed",
            313,
            || descent(1_500.0),
            |_| {},
            "AP | GPS | ALT [VNAV]",
        ),
        row(
            "path reached",
            313,
            || descent(1_500.0),
            |f| until_vertical(f, 1_200.0, Vertical::Descent),
            "AP | GPS | VNAV* [ALTV]",
        ),
        row(
            "the selected altitude is the higher one",
            306,
            || descent(3_500.0),
            |f| until_vertical(f, 1_200.0, Vertical::Descent),
            "AP | GPS | VNAV* [ALTS]",
        ),
        row(
            "nearing the target",
            314,
            descending,
            |f| until_vertical(f, 600.0, Vertical::DescentCapture),
            "AP | GPS | ALTV* [ALT]",
        ),
        row(
            "target reached",
            314,
            descending,
            |f| until_vertical(f, 700.0, Vertical::Altitude),
            "AP | GPS | ALT*",
        ),
        row(
            "waypoint passed before the target was reached",
            313,
            descending,
            |f| {
                let left = |f: &Flier| f.suite.fms.guidance.and_then(|way| way.distance_nm);
                assert!(f.fly_until(1_200.0, |f| left(f).is_some_and(|nm| nm < 1.0)));
                f.altitude_ft += 1_500.0;
                until_vertical(f, 120.0, Vertical::Pitch);
            },
            "AP | GPS | VNAV! PIT [ALTS]",
        ),
        row(
            "deselected",
            302,
            descending,
            |f| press(f, &[AfcsKey::Descent]),
            "AP | GPS | PIT [ALTS]",
        ),
    ]);
}

#[test]
fn a_descent_that_waits_or_ends_gives_way_to_the_other_modes() {
    check(&[
        row(
            "another mode while the target is captured",
            314,
            descending,
            |f| {
                until_vertical(f, 600.0, Vertical::DescentCapture);
                press(f, &[AfcsKey::VerticalSpeed]);
            },
            "AP | GPS | VS [ALTS]",
        ),
        row(
            "another altitude selected while the target is captured",
            314,
            descending,
            |f| {
                until_vertical(f, 600.0, Vertical::DescentCapture);
                f.fly(1.0);
                select_altitude(f, 1_000.0);
                until_vertical(f, 60.0, Vertical::Altitude);
            },
            "AP | GPS | ALT*",
        ),
        row(
            "armed and deselected",
            313,
            || descent(1_500.0),
            |f| press(f, &[AfcsKey::Descent]),
            "AP | GPS | ALT",
        ),
        row(
            "armed in pitch hold",
            313,
            || descent(1_500.0),
            |f| press(f, &[AfcsKey::Altitude]),
            "AP | GPS | PIT [ALTV] [VNAV]",
        ),
        row(
            "armed with the selected altitude the higher one",
            313,
            || descent(3_500.0),
            |f| press(f, &[AfcsKey::Altitude]),
            "AP | GPS | PIT [ALTS] [VNAV]",
        ),
    ]);
}

/// Past the start of the descent, which must have been in scale meanwhile.
pub(super) fn past_the_start(flier: &mut Flier) {
    let below = |f: &Flier| {
        let path = f.suite.vnav.path;
        path.and_then(|path| path.above_ft)
            .is_some_and(|above| above > 300.0)
    };
    assert!(flier.fly_until(1_000.0, below));
}

#[test]
fn a_descent_waits_for_a_selected_altitude_below() {
    check(&[
        row(
            "above",
            312,
            || descent(6_000.0),
            past_the_start,
            "AP | GPS | ALT [VNAV]",
        ),
        row(
            "here",
            312,
            || descent(5_000.0),
            past_the_start,
            "AP | GPS | ALT [VNAV]",
        ),
        row(
            "less than 75 feet below",
            312,
            || descent(4_940.0),
            past_the_start,
            "AP | GPS | ALT [VNAV]",
        ),
        row(
            "until its waypoint is passed",
            313,
            || descent(6_000.0),
            |f| {
                past_the_start(f);
                assert!(f.fly_until(1_000.0, |f| f.suite.vnav.path.is_none()));
                f.fly(0.1);
            },
            "AP | GPS | VNAV! ALT",
        ),
    ]);
}

#[test]
fn another_mode_interrupts_a_descent() {
    check(&[
        row(
            "altitude",
            312,
            descending,
            |f| {
                press(f, &[AfcsKey::Altitude]);
                f.fly(60.0);
            },
            "AP | GPS | ALT [VNAV]",
        ),
        row(
            "steeper, until the path is met again",
            312,
            descending,
            |f| {
                press(f, &[AfcsKey::Altitude]);
                f.fly(40.0);
                press(f, &[AfcsKey::VerticalSpeed, AfcsKey::Wheel(-14)]);
                f.thrust -= 0.6;
                until_vertical(f, 300.0, Vertical::Descent);
            },
            "AP | GPS | VNAV* [ALTV]",
        ),
        row(
            "position lost",
            313,
            descending,
            |f| {
                f.gps = false;
                f.fly(0.1);
            },
            "AP | GPS! ROL | VNAV! PIT [ALTS]",
        ),
        row(
            "descent cancelled",
            313,
            descending,
            |f| {
                f.send(Command::Vnav(VnavCommand::Set(None)));
                f.fly(0.1);
            },
            "AP | GPS | VNAV! PIT [ALTS]",
        ),
    ]);
}

#[test]
fn a_descent_far_off_its_path_is_given_up_when_too_fast() {
    let mut flier = descending();
    // A lower setting of the altimeter puts the aircraft 300 feet above the path.
    flier.send(Command::Select(Select::Baro(30.22)));
    flier.fly(0.5);
    assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Descent));
    flier.tas_kt = 175.0;
    flier.fly(0.2);
    assert_eq!(status_box(&flier), "AP | GPS | VNAV! PIT [ALTV] [VNAV]");
}

#[test]
fn the_key_of_a_lost_descent_ends_its_flashing() {
    check(&[
        row(
            "while the descent waits to be met again",
            303,
            descending,
            |f| {
                f.send(Command::Select(Select::Baro(30.22)));
                f.tas_kt = 175.0;
                f.fly(0.2);
                assert_eq!(status_box(f), "AP | GPS | VNAV! PIT [ALTV] [VNAV]");
                press(f, &[AfcsKey::Descent]);
            },
            "AP | GPS | PIT [ALTS]",
        ),
        row(
            "while there is no descent any more",
            303,
            descending,
            |f| {
                f.send(Command::Vnav(VnavCommand::Set(None)));
                f.fly(0.1);
                press(f, &[AfcsKey::Descent]);
            },
            "AP | GPS | PIT [ALTS]",
        ),
    ]);
}

/// The director gives the descent up, whoever flies it. Only the protection from the speed is
/// the autopilot's.
#[test]
fn a_pilot_by_hand_loses_the_descent_when_too_fast_as_the_autopilot_does() {
    let mut flier = descending();
    press(&mut flier, &[AfcsKey::Disconnect, AfcsKey::Acknowledge]);
    flier.send(Command::Select(Select::Baro(30.22)));
    flier.fly(0.5);
    assert_eq!(status_box(&flier), " | GPS | VNAV [ALTV]");
    flier.tas_kt = 175.0;
    flier.fly(0.2);
    assert_eq!(status_box(&flier), " | GPS | VNAV! PIT [ALTV] [VNAV]");
    assert_eq!(
        flier.suite.afcs.shown().speed.beyond,
        None,
        "nobody holds the pilot back"
    );
}

#[test]
fn a_changed_altimeter_setting_never_makes_a_descent_climb() {
    let mut flier = descending();
    flier.send(Command::Select(Select::Baro(29.62)));
    for _ in 0..40 {
        flier.fly(0.5);
        assert!(flier.vs_fpm < 60.0, "{}", flier.vs_fpm);
    }
    let FlightData { altitude_ft, .. } = flier.suite.flight;
    assert!(altitude_ft.is_some());
    assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Descent));
}
