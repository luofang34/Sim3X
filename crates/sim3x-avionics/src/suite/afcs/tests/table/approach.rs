//! Localizers, their back courses, glide slopes and glidepaths.

use super::*;
use crate::navdata::FixRole;
use crate::sensed::{NavGuidance, Sensed};
use crate::suite::nav::LocalizerSwitch;

pub(super) fn approach(flier: &mut Flier) {
    press(
        flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Approach],
    );
}

/// The receiver's approach flown on the satellite course until the source changes itself.
pub(super) fn inbound() -> Flier {
    let mut flier = Flier::at(270.0, 36.0, 90.0);
    flier.altitude_ft = 2_000.0;
    select_altitude(&mut flier, 5_000.0);
    tune(&mut flier, LOCALIZER_KHZ);
    load(&mut flier, "I09");
    flier.send(Command::Plan(PlanCommand::ActivateApproach));
    flier.fly(0.2);
    flier
}

/// The source has changed itself to the localizer.
pub(super) fn switched(flier: &Flier) -> bool {
    flier.suite.nav.localizer_switch == LocalizerSwitch::Automatic
}

/// The satellite approach, within one dot of its course.
pub(super) fn satellite() -> Flier {
    let mut flier = Flier::at(270.0, 36.0, 90.0);
    flier.altitude_ft = 2_000.0;
    select_altitude(&mut flier, 5_000.0);
    load(&mut flier, "R09");
    flier.send(Command::Plan(PlanCommand::ActivateApproach));
    flier.fly(0.2);
    flier
}

#[test]
fn a_localizer_is_flown_the_way_it_is_met() {
    let navigate: fn(&mut Flier) = |f| press(f, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
    check(&[
        row(
            "front course",
            328,
            on_localizer,
            navigate,
            "AP | LOC | PIT [ALTS]",
        ),
        row(
            "away from the runway",
            328,
            || at_localizer(270.0, 9.0, 270.0),
            navigate,
            "AP | BC | PIT [ALTS]",
        ),
        row(
            "armed ahead of it",
            328,
            || at_localizer(278.0, 9.0, 130.0),
            navigate,
            "AP | [LOC] ROL | PIT [ALTS]",
        ),
        row(
            "armed for the front course and met on the back course",
            328,
            || at_localizer(290.0, 12.0, 230.0),
            |f| {
                // Armed on a heading to the front course, met on one to the back course.
                f.heading_true = 130.0;
                f.fly(0.1);
                press(f, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
                f.heading_true = 230.0;
                until_lateral(f, 400.0, Lateral::BackCourse);
            },
            "AP | BC* | PIT [ALTS]",
        ),
        row(
            "position lost",
            321,
            on_localizer,
            |f| {
                press(f, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
                f.gps = false;
                f.fly(0.1);
            },
            "AP | LOC! ROL | PIT [ALTS]",
        ),
    ]);
}

#[test]
fn a_glide_slope_follows_its_localizer() {
    check(&[
        row(
            "on the course",
            329,
            on_localizer,
            approach,
            "AP | LOC | ALT [GS]",
        ),
        row(
            "beside the course",
            329,
            || at_localizer(278.0, 9.0, 130.0),
            approach,
            "AP | [LOC] ROL | ALT [GS]",
        ),
        row(
            "slope reached",
            316,
            on_localizer,
            |f| {
                approach(f);
                until_vertical(f, 300.0, Vertical::Glideslope);
            },
            "AP | LOC | GS*",
        ),
        row(
            "slope reached beside the course",
            322,
            || at_localizer(282.0, 7.5, 90.0),
            |f| {
                approach(f);
                until_vertical(f, 120.0, Vertical::Glideslope);
            },
            "AP | [LOC] ROL | ALT [GS]",
        ),
    ]);
}

#[test]
fn a_glide_slope_is_given_up_or_lost() {
    check(&[
        row(
            "navigation once",
            330,
            on_localizer,
            |f| {
                approach(f);
                press(f, &[AfcsKey::Navigation]);
            },
            "AP | LOC | ALT",
        ),
        row(
            "navigation twice",
            330,
            on_localizer,
            |f| {
                approach(f);
                press(f, &[AfcsKey::Navigation, AfcsKey::Navigation]);
            },
            "AP | ROL | ALT",
        ),
        row(
            "heading takes the slope off too",
            330,
            on_localizer,
            |f| {
                approach(f);
                press(f, &[AfcsKey::Heading]);
            },
            "AP | HDG | ALT",
        ),
        row(
            "slope lost",
            331,
            on_localizer,
            |f| {
                approach(f);
                until_vertical(f, 300.0, Vertical::Glideslope);
                f.fly(11.0);
                f.fault = super::paths::without_slope;
                f.fly(0.1);
            },
            "AP | LOC | GS! PIT [ALTS]",
        ),
        row(
            "localizer lost",
            331,
            on_localizer,
            |f| {
                approach(f);
                until_vertical(f, 300.0, Vertical::Glideslope);
                f.fly(11.0);
                f.fault = |sensed| sensed.nav = [None, None];
                f.fly(0.1);
            },
            "AP | LOC! ROL | GS! PIT [ALTS]",
        ),
    ]);
}

/// The whole approach asked for while the satellite course still leads.
pub(super) fn approach_from_afar(flier: &mut Flier) {
    press(flier, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
    press(flier, &[AfcsKey::Altitude, AfcsKey::Approach]);
}

#[test]
fn the_source_changes_itself_on_the_way_in() {
    check(&[
        row(
            "approach armed on the satellite course",
            322,
            inbound,
            approach_from_afar,
            "AP | [LOC] GPS | ALT [GS]",
        ),
        row(
            "the approach given up before the source changes",
            296,
            inbound,
            |f| {
                approach_from_afar(f);
                press(f, &[AfcsKey::Navigation]);
            },
            "AP | [LOC] GPS | ALT",
        ),
        row(
            "and navigation pressed again",
            296,
            inbound,
            |f| {
                approach_from_afar(f);
                press(f, &[AfcsKey::Navigation, AfcsKey::Navigation]);
            },
            "AP | GPS | ALT",
        ),
    ]);
}

#[test]
fn the_localizer_takes_over_from_the_satellite_course() {
    check(&[
        row(
            "navigation only, and the source changes",
            322,
            inbound,
            |f| {
                press(
                    f,
                    &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude],
                );
                f.fly_until(1_500.0, switched);
                f.fly(0.1);
                until_lateral(f, 60.0, Lateral::Localizer);
            },
            "AP | LOC* | ALT",
        ),
        row(
            "navigation once, after the source has changed",
            296,
            inbound,
            |f| given_up(f, &[AfcsKey::Navigation]),
            "AP | GPS | ALT",
        ),
        row(
            "navigation twice, after the source has changed",
            302,
            inbound,
            |f| given_up(f, &[AfcsKey::Navigation, AfcsKey::Navigation]),
            "AP | ROL | ALT",
        ),
        row(
            "final fix crossed beside the localizer",
            322,
            inbound,
            |f| {
                press(
                    f,
                    &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude],
                );
                f.fault = beside_localizer;
                until_lateral(f, 1_500.0, Lateral::Roll);
            },
            "AP | [LOC] GPS! ROL | ALT",
        ),
        row(
            "source changed back by hand",
            322,
            inbound,
            |f| {
                press(
                    f,
                    &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude],
                );
                until_lateral(f, 1_500.0, Lateral::Localizer);
                choose(f, NavSource::Gps);
                f.fly(0.1);
            },
            "AP | LOC! ROL | ALT",
        ),
    ]);
}

/// On to the leg that ends at the missed approach point, below the path. Then the crew stops
/// the sequence of the plan, and the aircraft flies on through the path.
fn through_the_path(f: &mut Flier, stop: PlanCommand) {
    let above_ft = |f: &Flier| {
        let path = f.suite.fms.final_path.unwrap();
        f.altitude_ft - path.height_ft(path.out_nm(f.at)).unwrap()
    };
    f.altitude_ft = 1_500.0;
    // Measured there before the sequence stops.
    f.fly(1.0);
    approach(f);
    let last = Some(FixRole::MissedApproachPoint);
    let end = |f: &Flier| f.suite.fms.leg.as_ref().map(|leg| leg.to.role());
    assert!(f.fly_until(1_500.0, |f| end(f) == last));
    assert!(above_ft(f) < -100.0);
    f.send(Command::Plan(stop));
    assert!(f.fly_until(300.0, |f| above_ft(f) > 50.0));
}

#[test]
fn a_glidepath_is_not_captured_while_the_sequence_of_the_plan_stands() {
    check(&[
        row(
            "path reached with a course held by the crew",
            316,
            satellite,
            |f| through_the_path(f, PlanCommand::Obs(Some(101.0))),
            "AP | GPS | ALT [GP]",
        ),
        row(
            "path reached with the plan stopped by the crew",
            316,
            satellite,
            |f| through_the_path(f, PlanCommand::Suspend),
            "AP | GPS | ALT [GP]",
        ),
    ]);
}

#[test]
fn a_glidepath_follows_its_satellite_course() {
    check(&[
        row("armed", 329, satellite, approach, "AP | GPS | ALT [GP]"),
        row(
            "path reached",
            316,
            satellite,
            |f| {
                approach(f);
                until_vertical(f, 1_500.0, Vertical::Glidepath);
            },
            "AP | GPS | GP*",
        ),
        row(
            "navigation once",
            329,
            satellite,
            |f| {
                approach(f);
                press(f, &[AfcsKey::Navigation]);
            },
            "AP | GPS | ALT",
        ),
        row(
            "go around",
            299,
            satellite,
            |f| {
                approach(f);
                until_vertical(f, 1_500.0, Vertical::Glidepath);
                press(f, &[AfcsKey::TakeoffGoAround]);
                f.fly(0.1);
            },
            "AP | GA | GA [ALTS]",
        ),
        row(
            "approach again",
            302,
            satellite,
            |f| {
                approach(f);
                press(f, &[AfcsKey::Approach]);
            },
            "AP | ROL | ALT",
        ),
        row(
            "approach without a path while on the course",
            301,
            on_course,
            |f| {
                press(
                    f,
                    &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Approach],
                );
                f.fly(0.1);
            },
            "AP | GPS | PIT [ALTS]",
        ),
    ]);
}

/// Presses `keys` as soon as the localizer is armed by the source changing itself.
fn given_up(flier: &mut Flier, keys: &[AfcsKey]) {
    press(
        flier,
        &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude],
    );
    // Too far beside it to be captured yet.
    flier.fault = beside_localizer;
    flier.fly_until(1_500.0, switched);
    flier.fly(0.1);
    assert_eq!(flier.suite.afcs.lateral_armed(), Some(Lateral::Localizer));
    press(flier, keys);
    flier.fly(1.0);
}

pub(super) fn beside_localizer(sensed: &mut Sensed) {
    if let Some(signal) = &mut sensed.nav[0]
        && let NavGuidance::Localizer { right_deg, .. } = &mut signal.guidance
    {
        *right_deg = 2.4;
    }
}

/// Nothing leads the needle there by itself, so there is no localizer to wait for.
#[test]
fn a_localizer_that_the_crew_has_to_choose_is_not_armed_before() {
    for (captures, modes) in [
        (true, "AP | [LOC] GPS | ALT [GS]"),
        (false, "AP | GPS | ALT"),
    ] {
        let mut flier = inbound();
        flier.suite.fms.navigator.captures_localizer = captures;
        approach_from_afar(&mut flier);
        flier.fly(0.1);
        assert_eq!(status_box(&flier), modes);
    }
}
