//! What the avionics may find around them, each with the facts a crew would see in it.
//!
//! The facts are written down here by hand, from where the aircraft was put and what was
//! taken away; none is asked of the director.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::super::{AfcsKey, Lateral, Vertical};
use super::super::table;
use super::facts::Fact::{self, *};
use super::facts::{Facts, LOSSES};
use crate::aircraft::AutopilotFit;
use crate::command::{Command, NavCommand, Select};
use crate::demo::{Flier, STEP_S};
use crate::navdata::Database;
use crate::sensed::{NavGuidance, Sensed};
use crate::suite::Suite;
use crate::suite::fms::PlanCommand;
use crate::suite::nav::NavSource;

/// A place in the sky and what works there.
pub(super) struct World {
    pub(super) name: String,
    pub(super) suite: Suite,
    pub(super) facts: Facts,
}

const EVERYTHING_WORKS: &[Fact] = &[Attitude, Heading, Track, Air, Position, Servos];
/// A plan followed on satellites.
const PLAN: &[Fact] = &[GpsSource, Guided, Near];
/// The satellite course and the localizer of an approach.
const BY_LOCALIZER: &[Fact] = &[GpsSource, Guided, Near, LocalizerAhead];
const BY_GLIDEPATH: &[Fact] = &[GpsSource, Guided, Near, GlidepathAhead];
/// The end of a descent comes before the selected altitude, and that is well below.
const FIRST: &[Fact] = &[DescentAhead, Room, TargetFirst];
const ABOVE: &[Fact] = &[DescentAhead, Descent, DescentInScale, Room, TargetFirst];
const FOLLOWED: &[Fact] = &[
    DescentAhead,
    Descent,
    DescentInScale,
    DescentMet,
    Room,
    TargetFirst,
];

fn beside_localizer(sensed: &mut Sensed) {
    if let Some(signal) = &mut sensed.nav[0]
        && let NavGuidance::Localizer { right_deg, .. } = &mut signal.guidance
    {
        *right_deg = 2.4;
    }
}

/// Climbing to the selected altitude, nearly there, or level at it.
fn climbing(below_ft: f64, vs_fpm: f64) -> Flier {
    let mut flier = table::on_course();
    table::select_altitude(&mut flier, 3_000.0 + below_ft);
    flier.vs_fpm = vs_fpm;
    flier.fly(STEP_S);
    flier
}

/// On the way in to the approach `key`, the localizer tuned.
fn inbound(key: &str, nm: f64) -> Flier {
    let mut flier = Flier::at(270.0, nm, 90.0);
    flier.altitude_ft = 2_000.0;
    table::select_altitude(&mut flier, 5_000.0);
    table::tune(&mut flier, crate::demo::LOCALIZER_KHZ);
    table::load(&mut flier, key);
    flier.send(Command::Plan(PlanCommand::ActivateApproach));
    flier.fly(0.2);
    flier
}

fn hold_altitude(flier: &mut Flier, last: AfcsKey) {
    table::press(flier, &[AfcsKey::Autopilot, AfcsKey::Altitude, last]);
}

/// On the glide slope or the glidepath.
fn on_path(mut flier: Flier, path: Vertical) -> Flier {
    hold_altitude(&mut flier, AfcsKey::Approach);
    table::until_vertical(&mut flier, 1_500.0, path);
    assert_eq!(flier.suite.afcs.vertical, path);
    flier
}

/// The source has changed itself, a little too far beside the localizer to capture it.
fn switched() -> Flier {
    let mut flier = inbound("I09", 36.0);
    hold_altitude(&mut flier, AfcsKey::Nav);
    flier.fault = beside_localizer;
    assert!(flier.fly_until(1_500.0, |f| f.suite.nav.source != NavSource::Gps));
    flier.fly(1.0);
    flier
}

fn past_final_fix() -> Flier {
    let mut flier = switched();
    assert!(flier.fly_until(600.0, |f| f.suite.afcs.lateral == Lateral::Roll));
    flier.fly(1.0);
    flier
}

fn gps_by_hand() -> Flier {
    let mut flier = switched();
    flier.send(Command::Nav(NavCommand::Source(NavSource::Gps)));
    flier.fly(1.0);
    flier
}

/// On that descent, with the approach armed.
fn on_descent_to(key: &str) -> Flier {
    let mut flier = table::descent_to(key);
    hold_altitude(&mut flier, AfcsKey::Nav);
    table::press(&mut flier, &[AfcsKey::Approach, AfcsKey::VerticalNav]);
    table::until_vertical(&mut flier, 1_200.0, Vertical::Profile);
    assert_eq!(flier.suite.afcs.vertical, Vertical::Profile);
    flier
}

fn on_descent(selected_ft: f64) -> Flier {
    let mut flier = table::descent(selected_ft);
    table::until_vertical(&mut flier, 1_200.0, Vertical::Profile);
    flier
}

fn ending() -> Flier {
    let mut flier = on_descent(1_500.0);
    flier.thrust -= 0.8;
    table::until_vertical(&mut flier, 1_200.0, Vertical::ProfileCapture);
    flier
}

/// Two hundred feet above the path of the descent.
fn above_descent() -> Flier {
    let mut flier = on_descent(1_500.0);
    flier.altitude_ft += 200.0;
    flier.fly(0.2);
    flier
}

/// That descent ahead with the course some miles aside, where it can only be armed.
fn beside_descent() -> Flier {
    let mut flier = table::descent(1_500.0);
    flier.at = flier.at.moved(0.0, 4.0);
    flier.fly(0.2);
    flier
}

/// On the descent of the display's own plan.
fn own_descent() -> Flier {
    let mut flier = on_descent(1_500.0);
    let source = crate::suite::fms::PlanSource::Internal;
    flier.send(Command::Plan(PlanCommand::Source(source)));
    flier.fly(0.2);
    flier
}

/// The same with the needle of a station that the aircraft flies to.
fn descent_by_a_receiver() -> Flier {
    let mut flier = own_descent();
    table::tune(&mut flier, crate::demo::VOR_KHZ);
    table::choose(&mut flier, NavSource::Vloc(0));
    flier.fly(0.2);
    flier.send(Command::Select(Select::CentreCourse));
    flier.fly(0.2);
    flier
}

/// The same with a course held to the waypoint.
fn descent_on_a_held_course() -> Flier {
    let mut flier = own_descent();
    flier.send(Command::Plan(PlanCommand::Obs(Some(101.0))));
    flier.fly(0.2);
    flier
}

/// Where that descent has begun, with an altitude selected that is not below the aircraft.
fn descent_kept_back() -> Flier {
    let mut flier = table::descent(6_000.0);
    let begun = |f: &Flier| {
        let path = f.suite.vnav.path;
        path.and_then(|path| path.above_ft)
            .is_some_and(|above| above > 0.0)
    };
    assert!(flier.fly_until(1_200.0, begun));
    flier
}

/// On the way down to the runway of the satellite approach, past its final fix.
fn descent_past_final_fix() -> Flier {
    let mut flier = table::to_the_runway(2_000.0);
    table::press(&mut flier, &[AfcsKey::VerticalNav]);
    let past = |f: &Flier| f.suite.fms.past_final_fix();
    assert!(flier.fly_until(1_500.0, past));
    flier.fly(0.2);
    flier
}

/// The same place with the navigation database gone.
fn without_navdata(mut flier: Flier) -> Flier {
    flier.world.missing = [Database::Navigation].to_vec();
    flier.fly(6.0);
    flier
}

/// A name, the way there and what holds there.
type Place = (&'static str, fn() -> Flier, &'static [&'static [Fact]]);

const PLACES: &[Place] = &[
    ("cruise", table::cruise, &[&[GpsSource]]),
    ("course", table::on_course, &[PLAN]),
    (
        "beside course",
        table::beside_course,
        &[&[GpsSource, Guided]],
    ),
    ("radial", table::on_radial, &[&[Range, RangeHeard, Near]]),
    (
        "localizer",
        table::on_localizer,
        &[&[Localizer, Slope, Near]],
    ),
    (
        "radial without a database",
        || without_navdata(table::on_radial()),
        &[&[Range, RangeHeard, Near, NoNavdata]],
    ),
    (
        "localizer without a database",
        || without_navdata(table::on_localizer()),
        &[&[Localizer, Slope, Near, NoNavdata]],
    ),
    (
        "beside localizer",
        || table::at_localizer(278.0, 9.0, 130.0),
        &[&[Localizer, Slope]],
    ),
    (
        "back course",
        || table::at_localizer(270.0, 9.0, 270.0),
        &[&[Localizer, Slope, Near, Back]],
    ),
    (
        "beside back course",
        || table::at_localizer(278.0, 9.0, 230.0),
        &[&[Localizer, Slope, Back]],
    ),
    ("climbing", || climbing(90.0, 600.0), &[PLAN]),
    ("nearly up", || climbing(30.0, 600.0), &[PLAN]),
    ("level at it", || climbing(0.0, 0.0), &[PLAN]),
    (
        "glide slope",
        || on_path(table::on_localizer(), Vertical::Glideslope),
        &[&[Localizer, Slope, PathMet, Near]],
    ),
    (
        "localizer approach",
        || inbound("I09", 36.0),
        &[BY_LOCALIZER],
    ),
    (
        "satellite approach",
        || inbound("R09", 36.0),
        &[BY_GLIDEPATH],
    ),
    (
        "glidepath",
        || on_path(inbound("R09", 36.0), Vertical::Glidepath),
        &[BY_GLIDEPATH, &[Path, PathMet]],
    ),
    (
        "switched",
        switched,
        &[&[Localizer, Slope, Guided, SwitchedItself, Switched]],
    ),
    (
        "past final",
        past_final_fix,
        &[&[Localizer, Slope, PathMet, Guided, SwitchedItself]],
    ),
    ("GPS by hand", gps_by_hand, &[PLAN]),
    ("before descent", || table::descent(1_500.0), &[PLAN, FIRST]),
    (
        "beside descent",
        beside_descent,
        &[&[GpsSource, Guided], FIRST],
    ),
    ("on descent", || on_descent(1_500.0), &[PLAN, FOLLOWED]),
    (
        "descent to the selected altitude",
        || on_descent(2_000.0),
        &[
            PLAN,
            &[DescentAhead, Descent, DescentInScale, DescentMet, Room],
        ],
    ),
    (
        "end of descent",
        ending,
        &[PLAN, &[DescentAhead, Descent, Room, TargetFirst]],
    ),
    ("above descent", above_descent, &[PLAN, ABOVE]),
    (
        "own descent",
        own_descent,
        &[PLAN, FOLLOWED, &[FreeDescent]],
    ),
    (
        "descent by a receiver",
        descent_by_a_receiver,
        &[&[Range, RangeHeard, Near, Guided, FreeDescent], FOLLOWED],
    ),
    (
        "descent on a held course",
        descent_on_a_held_course,
        &[PLAN, FOLLOWED, &[FreeDescent, CourseHeld]],
    ),
    (
        "descent kept back",
        descent_kept_back,
        &[PLAN, &[DescentAhead, Descent, DescentInScale, DescentMet]],
    ),
    (
        "descent past the final fix",
        descent_past_final_fix,
        &[BY_GLIDEPATH, FOLLOWED, &[Path, PastFinal]],
    ),
    (
        "descent to a localizer",
        || table::descent_to("I09"),
        &[BY_LOCALIZER, FIRST],
    ),
    (
        "descent to a glidepath",
        || table::descent_to("R09"),
        &[BY_GLIDEPATH, FIRST],
    ),
    (
        "on descent to a localizer",
        || on_descent_to("I09"),
        &[BY_LOCALIZER, FOLLOWED],
    ),
    (
        "on descent to a glidepath",
        || on_descent_to("R09"),
        &[BY_GLIDEPATH, FOLLOWED],
    ),
];

/// What an installation has, and the facts that tell so.
pub(super) type Installed = (AutopilotFit, &'static [Fact]);

/// The one of this flight deck.
pub(super) const WHOLE: Installed = (
    AutopilotFit {
        yaw_damper: false,
        level_key: true,
        track_mode: true,
        takeoff_mode: true,
        flies_go_around: true,
    },
    &[LevelKey, TrackMode, TakeoffMode, FliesGoAround],
);

/// One without all that can be left out.
pub(super) const BARE: Installed = (
    AutopilotFit {
        yaw_damper: false,
        level_key: false,
        track_mode: false,
        takeoff_mode: false,
        flies_go_around: false,
    },
    &[],
);

/// Every place with every loss, for an aircraft with what is `installed`.
pub(super) fn all((fit, has): Installed) -> Vec<World> {
    let works = Facts::default().with(EVERYTHING_WORKS).with(has);
    let mut worlds = Vec::new();
    for (place, reach, facts) in PLACES {
        let flier = reach();
        let here = facts.iter().fold(works, |all, more| all.with(more));
        for (loss, lose, less) in LOSSES {
            let mut suite = flier.suite.clone();
            suite.aircraft.autopilot.fit = fit;
            let mut sensed = suite.sensed.clone();
            lose(&mut sensed);
            suite.step(sensed, STEP_S, &flier.world);
            worlds.push(World {
                name: format!("{place} {loss}"),
                suite,
                facts: less(here),
            });
        }
    }
    worlds
}
