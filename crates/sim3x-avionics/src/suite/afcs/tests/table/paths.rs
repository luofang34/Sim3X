//! The path of an approach with a descent before it, and all that takes an aircraft off it.

use super::*;
use crate::refusal::DirectorRefusal;
use crate::sensed::{NavGuidance, Sensed};
use crate::suite::fms::{PlanCommand, PlanSource};

const AP: AfcsKey = AfcsKey::Autopilot;
const ALT: AfcsKey = AfcsKey::Altitude;
const APR: AfcsKey = AfcsKey::Approach;
const HDG: AfcsKey = AfcsKey::Heading;
const NAV: AfcsKey = AfcsKey::Navigation;
const VNAV: AfcsKey = AfcsKey::Descent;

/// Level on the way in to the approach `key` with the descent and the approach armed.
fn both(key: &str) -> Flier {
    let mut flier = descent_to(key);
    press(&mut flier, &[AP, ALT, NAV, VNAV, APR]);
    flier.fly(0.1);
    flier
}

fn descending(key: &str) -> Flier {
    let mut flier = both(key);
    until_vertical(&mut flier, 1_200.0, Vertical::Descent);
    flier.thrust -= 0.8;
    flier.fly(11.0);
    flier
}

#[test]
fn a_descent_and_the_path_of_an_approach_wait_together() {
    check(&[
        row(
            "glidepath",
            313,
            || both("R09"),
            |_| {},
            "AP | GPS | ALT [VNAV] [GP]",
        ),
        row(
            "glide slope",
            313,
            || both("I09"),
            |_| {},
            "AP | [LOC] GPS | ALT [VNAV] [GS]",
        ),
        row(
            "the approach first",
            84,
            || descent_to("R09"),
            |f| press(f, &[AP, ALT, APR, VNAV]),
            "AP | GPS | ALT [VNAV] [GP]",
        ),
        row(
            "the descent off again",
            302,
            || both("R09"),
            |f| press(f, &[VNAV]),
            "AP | GPS | ALT [GP]",
        ),
        row(
            "the approach off again, and the course with it",
            302,
            || both("R09"),
            |f| press(f, &[APR]),
            "AP | ROL | ALT",
        ),
        row(
            "only its path off again",
            296,
            || both("R09"),
            |f| press(f, &[NAV]),
            "AP | GPS | ALT [VNAV]",
        ),
        row(
            "on the descent",
            313,
            || descending("R09"),
            |_| {},
            "AP | GPS | VNAV [ALTV] [GP]",
        ),
        row(
            "the descent interrupted",
            312,
            || descending("R09"),
            |f| press(f, &[ALT]),
            "AP | GPS | ALT [VNAV] [GP]",
        ),
        row(
            "the descent taken off while it is flown",
            302,
            || descending("I09"),
            |f| press(f, &[VNAV]),
            "AP | [LOC] GPS | PIT [ALTS] [GS]",
        ),
        row(
            "the descent cancelled",
            313,
            || descending("R09"),
            |f| {
                f.send(Command::Vnav(VnavCommand::Set(None)));
                f.fly(0.1);
            },
            "AP | GPS | VNAV! PIT [ALTS] [GP]",
        ),
    ]);
}

/// What the box shows, each time it changes, until the path of the approach is flown.
fn shown_until(mut flier: Flier, path: Vertical) -> Vec<String> {
    let mut shown = Vec::from([status_box(&flier)]);
    for _ in 0..30_000 {
        flier.fly(0.1);
        let now = status_box(&flier).replace('*', "");
        if shown.last() != Some(&now) {
            shown.push(now);
        }
        if flier.suite.afcs.vertical() == Some(path) {
            break;
        }
    }
    shown
}

#[test]
fn a_descent_leads_to_the_path_of_the_approach() {
    let shown = shown_until(both("R09"), Vertical::Glidepath);
    let expected = [
        "AP | GPS | ALT [VNAV] [GP]",
        "AP | GPS | VNAV [ALTV] [GP]",
        "AP | GPS | ALTV [ALT] [GP]",
        "AP | GPS | ALT [GP]",
        "AP | GPS | GP",
    ];
    assert_eq!(shown, expected);
    let shown = shown_until(both("I09"), Vertical::Glideslope);
    let expected = [
        "AP | [LOC] GPS | ALT [VNAV] [GS]",
        "AP | [LOC] GPS | VNAV [ALTV] [GS]",
        "AP | [LOC] GPS | ALTV [ALT] [GS]",
        "AP | [LOC] GPS | ALT [GS]",
        "AP | LOC | ALT [GS]",
        "AP | LOC | GS",
    ];
    assert_eq!(shown, expected);
}

/// Level on the localizer until its glide slope is met, and settled on it.
pub(super) fn on_slope() -> Flier {
    let mut flier = on_localizer();
    press(&mut flier, &[AP, ALT, APR]);
    settle(flier, Vertical::Glideslope)
}

/// The same with a satellite approach.
pub(super) fn on_glidepath() -> Flier {
    on_glidepath_from(2_000.0)
}

/// Miles before the final fix, where the navigator does not end the approach.
fn early_on_glidepath() -> Flier {
    on_glidepath_from(3_000.0)
}

fn on_glidepath_from(altitude_ft: f64) -> Flier {
    let mut flier = descent_to("R09");
    flier.send(Command::Vnav(VnavCommand::Set(None)));
    flier.altitude_ft = altitude_ft;
    flier.fly(0.1);
    press(&mut flier, &[AP, ALT, APR]);
    settle(flier, Vertical::Glidepath)
}

fn settle(mut flier: Flier, path: Vertical) -> Flier {
    until_vertical(&mut flier, 1_500.0, path);
    flier.thrust -= 1.0;
    flier.fly(11.0);
    flier
}

fn without_position(flier: &mut Flier) {
    flier.gps = false;
    flier.fly(0.1);
}

/// The satellites still give a position, but none good enough for a glidepath.
pub(super) fn less_exact(sensed: &mut Sensed) {
    if let Some(fix) = &mut sensed.gps {
        fix.augmented = false;
    }
}

/// The localizer is there without its glide slope.
pub(super) fn without_slope(sensed: &mut Sensed) {
    if let Some(signal) = &mut sensed.nav[0]
        && let NavGuidance::Localizer { up_deg, .. } = &mut signal.guidance
    {
        *up_deg = None;
    }
}

#[test]
fn a_path_is_left_for_another_mode_or_lost_with_its_source() {
    check(&[
        row(
            "heading on the glide slope",
            312,
            on_slope,
            |f| press(f, &[AfcsKey::Heading]),
            "AP | HDG | PIT* [ALTS]",
        ),
        row(
            "heading on the glidepath",
            329,
            on_glidepath,
            |f| press(f, &[AfcsKey::Heading]),
            "AP | HDG | PIT* [ALTS]",
        ),
        row(
            "navigation on the glide slope",
            296,
            on_slope,
            |f| press(f, &[NAV]),
            "AP | LOC | PIT [ALTS]",
        ),
        row(
            "navigation on the glidepath",
            296,
            on_glidepath,
            |f| press(f, &[NAV]),
            "AP | GPS | PIT [ALTS]",
        ),
        row(
            "position lost on the glide slope",
            316,
            on_slope,
            without_position,
            "AP | LOC! ROL | GS! PIT [ALTS]",
        ),
        row(
            "position lost on the glidepath",
            329,
            on_glidepath,
            without_position,
            "AP | GPS! ROL | GP! PIT [ALTS]",
        ),
        row(
            "glidepath lost",
            329,
            early_on_glidepath,
            |f| {
                f.fault = less_exact;
                f.fly(5.0);
            },
            "AP | GPS | GP! PIT [ALTS]",
        ),
        // Navigator's guide, "Flying the LPV Approach": the approach is over, and no course left.
        row(
            "glidepath lost behind the final fix",
            329,
            on_glidepath,
            |f| {
                f.fault = less_exact;
                f.fly(5.0);
            },
            "AP | GPS! ROL | GP! PIT [ALTS]",
        ),
        row(
            "glidepath lost while it is waited for",
            322,
            || both("R09"),
            |f| {
                f.fly(1.0);
                f.send(Command::Plan(PlanCommand::Clear));
                f.fly(0.1);
            },
            "AP | GPS! ROL | GP! ALT",
        ),
    ]);
}

#[test]
fn a_path_is_flown_through_the_selected_altitude() {
    for (mut flier, path) in [
        (on_slope(), Vertical::Glideslope),
        (on_glidepath(), Vertical::Glidepath),
    ] {
        select_altitude(&mut flier, 1_400.0);
        assert!(flier.fly_until(300.0, |f| f.altitude_ft < 1_200.0));
        assert_eq!(flier.suite.afcs.vertical(), Some(path), "p. 315");
        assert_eq!(flier.suite.afcs.vertical_armed().altitude, None);
    }
}

#[test]
fn a_glidepath_is_not_captured_while_the_needle_is_at_full_scale() {
    let mut flier = descent_to("R09");
    flier.send(Command::Vnav(VnavCommand::Set(None)));
    flier.altitude_ft = 2_000.0;
    flier.fly(0.1);
    press(&mut flier, &[AP, ALT, APR]);
    let near = |f: &Flier| {
        let vdi = f.suite.nav.vdi;
        vdi.and_then(|vdi| vdi.up).is_some_and(|up| up < 0.35)
    };
    assert!(flier.fly_until(1_500.0, near));
    // Set down beside the course, further than the needle can show.
    flier.at = flier.at.moved(0.0, 1.3);
    let (mut met, mut was_captured) = (false, false);
    for _ in 0..600 {
        flier.fly(0.1);
        let right = flier.suite.nav.cdi.right.unwrap();
        let up = flier.suite.nav.vdi.and_then(|vdi| vdi.up).unwrap();
        met |= right.abs() >= 1.0 && up.abs() < 0.05;
        let captured = flier.suite.afcs.vertical() == Some(Vertical::Glidepath);
        assert!(
            was_captured || !captured || right.abs() < 1.0,
            "p. 316, captured with the needle at {right}"
        );
        was_captured = captured;
    }
    assert!(met, "the glidepath was crossed at full scale");
}

#[test]
fn only_the_front_course_leads_to_a_glide_slope() {
    let approach: fn(&mut Flier) = |f| {
        press(f, &[AP, ALT, APR]);
        f.fly(0.1);
    };
    check(&[
        row(
            "a hundred degrees off the front course",
            330,
            || at_localizer(270.0, 9.0, 190.0),
            approach,
            "AP | LOC | ALT [GS]",
        ),
        row(
            "a hundred and ten degrees off it",
            330,
            || at_localizer(270.0, 9.0, 200.0),
            approach,
            "AP | [LOC] ROL | ALT [GS]",
        ),
        row(
            "the same without a glide slope",
            328,
            || at_localizer(270.0, 9.0, 200.0),
            |f| press(f, &[AP, ALT, NAV]),
            "AP | BC | ALT",
        ),
        row(
            "outbound along it",
            328,
            || at_localizer(270.0, 9.0, 270.0),
            approach,
            "AP | [LOC] ROL | ALT [GS]",
        ),
    ]);
}

/// Turns the bug to `heading_true` and flies until the aircraft is on it.
fn turn_to(flier: &mut Flier, heading_true: f64, seconds: f64) {
    let magnetic = heading_true - crate::demo::VARIATION_DEG;
    flier.send(Command::Select(Select::Heading(magnetic)));
    flier.fly(seconds);
}

#[test]
fn a_procedure_turn_leads_back_to_the_localizer() {
    let mut flier = at_localizer(270.0, 8.0, 270.0);
    flier.send(Command::Select(Select::HeadingToCurrent));
    press(&mut flier, &[AP, ALT, AfcsKey::Heading, APR]);
    flier.fly(60.0);
    assert_eq!(status_box(&flier), "AP | [LOC] HDG | ALT [GS]", "outbound");
    turn_to(&mut flier, 225.0, 60.0);
    assert_eq!(
        status_box(&flier),
        "AP | [LOC] HDG | ALT [GS]",
        "off the course"
    );
    turn_to(&mut flier, 135.0, 30.0);
    turn_to(&mut flier, 45.0, 30.0);
    until_lateral(&mut flier, 300.0, Lateral::Localizer);
    assert_eq!(
        status_box(&flier),
        "AP | LOC* | ALT [GS]",
        "p. 331, inbound"
    );
    until_vertical(&mut flier, 400.0, Vertical::Glideslope);
    assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Glideslope));
    let right = flier.suite.nav.cdi.right.unwrap();
    assert!(right.abs() < 0.2, "{right}");
}

/// That descent in cruise, before the director is asked for anything, by the plan of
/// `source`.
fn before_descent(source: PlanSource) -> Flier {
    let mut flier = descent_to("R09");
    flier.send(Command::Plan(PlanCommand::Source(source)));
    flier.fly(0.2);
    press(&mut flier, &[AP, ALT]);
    flier
}

#[test]
fn the_navigators_descent_goes_with_its_course_alone() {
    let refused = Err(DirectorRefusal::NotOnGps.into());
    let navigator: fn() -> Flier = || before_descent(PlanSource::Navigator);
    // Beside the course GPS can only be armed, which is not enough.
    let mut flier = navigator();
    flier.at = flier.at.moved(0.0, 4.0);
    flier.fly(0.2);
    for keys in [&[][..], &[HDG], &[NAV]] {
        press(&mut flier, keys);
        assert_eq!(flier.ask(Command::Afcs(VNAV)), refused, "{keys:?}");
        assert!(!flier.suite.afcs.vertical_armed().descent);
    }
    assert_eq!(flier.suite.afcs.lateral_armed(), Some(Lateral::Gps));

    check(&[
        row(
            "on GPS",
            84,
            navigator,
            |f| press(f, &[NAV, VNAV]),
            "AP | GPS | ALT [VNAV]",
        ),
        row(
            "armed, and GPS left for a heading",
            84,
            navigator,
            |f| press(f, &[NAV, VNAV, HDG]),
            "AP | HDG | ALT",
        ),
        row(
            "flown, and GPS left for a heading",
            84,
            || {
                let mut flier = before_descent(PlanSource::Navigator);
                press(&mut flier, &[NAV, VNAV]);
                until_vertical(&mut flier, 1_200.0, Vertical::Descent);
                flier
            },
            |f| press(f, &[HDG]),
            "AP | HDG | PIT* [ALTS]",
        ),
        row(
            "by the display's own plan in any lateral mode",
            302,
            || before_descent(PlanSource::Internal),
            |f| press(f, &[HDG, VNAV]),
            "AP | HDG | ALT [VNAV]",
        ),
    ]);
}
