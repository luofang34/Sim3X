//! The director comes on, changes its modes by key, and goes off.

use super::*;
use AfcsKey::*;

#[test]
fn a_key_brings_the_director_on_in_its_modes() {
    check(&[
        row(
            "director",
            301,
            cruise,
            |f| press(f, &[Director]),
            " | ROL | PIT [ALTS]",
        ),
        row(
            "autopilot",
            299,
            cruise,
            |f| press(f, &[Autopilot]),
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "altitude",
            301,
            cruise,
            |f| press(f, &[Altitude]),
            " | ROL | ALT",
        ),
        row(
            "vertical speed",
            301,
            cruise,
            |f| press(f, &[VerticalSpeed]),
            " | ROL | VS [ALTS]",
        ),
        row(
            "airspeed",
            302,
            cruise,
            |f| press(f, &[Airspeed]),
            " | ROL | IAS [ALTS]",
        ),
        row(
            "heading",
            302,
            cruise,
            |f| press(f, &[Heading]),
            " | HDG | PIT [ALTS]",
        ),
        row(
            "track",
            302,
            cruise,
            |f| press(f, &[Track]),
            " | TRK | PIT [ALTS]",
        ),
    ]);
}

#[test]
fn an_approach_or_a_descent_brings_the_director_on_too() {
    check(&[
        row(
            "approach with a glide slope",
            302,
            on_localizer,
            |f| press(f, &[Approach]),
            " | LOC | PIT [ALTS] [GS]",
        ),
        row(
            "approach with a glidepath",
            302,
            || descent_to("R09"),
            |f| press(f, &[Approach]),
            " | GPS | PIT [ALTS] [GP]",
        ),
        row(
            "approach on a station",
            302,
            on_radial,
            |f| press(f, &[Approach]),
            " | VOR | PIT [ALTS]",
        ),
        row(
            "descent along the display's own plan",
            302,
            || {
                let mut flier = descent_to("R09");
                let own = crate::suite::fms::PlanSource::Internal;
                flier.send(Command::Plan(PlanCommand::Source(own)));
                flier.fly(0.1);
                flier
            },
            |f| press(f, &[Descent]),
            " | ROL | PIT [ALTV] [VNAV]",
        ),
        row(
            "descent along the navigator's plan",
            84,
            || descent_to("R09"),
            |f| press(f, &[Descent]),
            "",
        ),
    ]);
}

#[test]
fn a_course_key_brings_the_director_on_with_something_to_follow() {
    check(&[
        row(
            "navigation",
            302,
            on_course,
            |f| press(f, &[Navigation]),
            " | GPS | PIT [ALTS]",
        ),
        row(
            "navigation off course",
            321,
            beside_course,
            |f| press(f, &[Navigation]),
            " | [GPS] ROL | PIT [ALTS]",
        ),
        row(
            "navigation without a signal",
            302,
            cruise,
            |f| press(f, &[Navigation]),
            "",
        ),
        row(
            "approach without a signal",
            302,
            cruise,
            |f| press(f, &[Approach]),
            "",
        ),
        row(
            "descent without a profile",
            302,
            cruise,
            |f| press(f, &[Descent]),
            "",
        ),
        row(
            "level",
            332,
            cruise,
            |f| press(f, &[Level]),
            "AP | LVL | LVL",
        ),
        row(
            "go around in the air",
            301,
            cruise,
            |f| press(f, &[TakeoffGoAround]),
            " | GA | GA [ALTS]",
        ),
        row(
            "takeoff on the ground",
            301,
            parked,
            |f| press(f, &[TakeoffGoAround]),
            " | TO | TO [ALTS]",
        ),
    ]);
}

fn parked() -> Flier {
    let mut flier = cruise();
    flier.fault = |sensed| sensed.on_ground = true;
    flier.fly(0.1);
    flier
}

#[test]
fn the_same_key_again_takes_its_mode_off() {
    check(&[
        row(
            "heading",
            302,
            cruise,
            |f| press(f, &[Autopilot, Heading, Heading]),
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "track",
            302,
            cruise,
            |f| press(f, &[Autopilot, Track, Track]),
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "altitude",
            302,
            cruise,
            |f| press(f, &[Autopilot, Altitude, Altitude]),
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "vertical speed",
            302,
            cruise,
            |f| press(f, &[Autopilot, VerticalSpeed, VerticalSpeed]),
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "airspeed",
            302,
            cruise,
            |f| press(f, &[Autopilot, Airspeed, Airspeed]),
            "AP | ROL | PIT [ALTS]",
        ),
    ]);
}

#[test]
fn a_navigation_key_again_takes_its_mode_off() {
    check(&[
        row(
            "navigation",
            329,
            on_course,
            |f| press(f, &[Autopilot, Navigation, Navigation]),
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "armed navigation",
            296,
            beside_course,
            |f| press(f, &[Autopilot, Navigation, Navigation]),
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "level",
            332,
            cruise,
            |f| press(f, &[Autopilot, Level, Level]),
            "AP | LVL | LVL",
        ),
        row(
            "autopilot",
            299,
            cruise,
            |f| press(f, &[Autopilot, Heading, Autopilot]),
            "yellow AP | HDG | PIT [ALTS]",
        ),
        row(
            "director with the autopilot on",
            296,
            cruise,
            |f| press(f, &[Autopilot, Director]),
            "AP | ROL | PIT [ALTS]",
        ),
        row(
            "director",
            301,
            cruise,
            |f| press(f, &[Director, Heading, Director]),
            "",
        ),
        row(
            "any mode key out of level",
            332,
            cruise,
            |f| press(f, &[Autopilot, Level, Heading, Altitude]),
            "AP | HDG | ALT",
        ),
        row(
            "level drops what is armed",
            302,
            beside_course,
            |f| press(f, &[Autopilot, Navigation, Level]),
            "AP | LVL | LVL",
        ),
        row(
            "go around drops what is armed",
            301,
            beside_course,
            |f| press(f, &[Autopilot, Navigation, TakeoffGoAround]),
            "AP | GA | GA [ALTS]",
        ),
    ]);
}
