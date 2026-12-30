//! What a glide leaves alone, and how it ends.

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use super::super::{GlideCommand, GlideFailure};
use super::{LOOKS_S, ask, destination, hear, last_sound, said, silent};
use crate::command::{Command, Select};
use crate::demo::{FIELD, Flier, World, point};
use crate::navdata::{NavDb, NavPoint, PointKind, Site};
use crate::refusal::{PlanRefusal, Refusal};
use crate::sensed::{NavigatorLink, Sensed};
use crate::suite::afcs::{AfcsKey, Lateral, Vertical};
use crate::suite::alerts::Sound;
use crate::suite::beside::BuiltIn;
use crate::suite::fms::{
    FlightPlan, LegKind, NavigatorCommand, PlanCommand, PlanEdit, PlanSource, StoredCommand,
};
use GlideCommand::{Activate, Cancel, Switch};

fn plan(command: PlanCommand) -> Command {
    Command::Plan(command)
}

fn navigator(command: PlanCommand) -> Command {
    Command::Navigator(NavigatorCommand::Plan(command))
}

fn insert(point: NavPoint) -> PlanCommand {
    PlanCommand::Edit(PlanEdit::Insert(usize::MAX, Box::new(point)))
}

fn fix(ident: &str, course: f64, nm: f64) -> NavPoint {
    point(ident, PointKind::Fix, course, nm)
}

/// An aircraft without its engine in reach of the airport, which flies the second leg of a
/// plan of the external navigator.
fn on_its_way() -> Flier {
    let mut flier = silent(7.0, 6_000.0, 90.0);
    for (ident, nm) in [("ALPHA", 20.0), ("BRAVO", 10.0), ("CHARL", 2.0)] {
        flier.send(plan(insert(fix(ident, 270.0, nm))));
    }
    flier.send(plan(PlanCommand::ActivateLeg(2)));
    flier.fly(1.0);
    assert_eq!(flier.suite.fms.leg.as_ref().unwrap().kind, LegKind::Plan(2));
    flier
}

fn scale(flier: &Flier) -> f64 {
    flier.suite.fms.guidance.unwrap().full_scale_nm
}

#[test]
fn cancelling_brings_the_plan_back_and_leaves_the_aircraft_as_it_flies() {
    for (how, key, lateral) in [
        (Cancel, None, Lateral::Roll),
        (Switch, None, Lateral::Roll),
        (Cancel, Some(AfcsKey::Heading), Lateral::Heading),
    ] {
        let mut flier = on_its_way();
        let before = flier.suite.fms.clone();
        let full_scale = scale(&flier);
        ask(&mut flier, Switch).unwrap();
        assert!((scale(&flier) - 0.3).abs() < 1e-9);
        assert!(flier.suite.fms.plan.legs.is_empty());
        flier.send(Command::Afcs(AfcsKey::Wheel(-5)));
        if let Some(key) = key {
            flier.send(Command::Afcs(key));
        }
        flier.fly(20.0);
        assert!((scale(&flier) - 0.3).abs() < 1e-9);
        let radios = flier.suite.radios.clone();
        ask(&mut flier, how).unwrap();
        let suite = &flier.suite;
        assert_eq!(suite.emergency_glide.active, None);
        assert_eq!(last_sound(&flier), Sound::GlideCancelled);
        assert!(suite.afcs.is_engaged());
        assert_eq!(suite.afcs.lateral(), Some(lateral));
        assert_eq!(suite.afcs.vertical(), Some(Vertical::Airspeed));
        // The wheel was turned five clicks down from the speed of the best glide.
        let wanted_kt = suite.aircraft.glide_kt + 5.0;
        assert!((suite.afcs.reference().unwrap().number() - wanted_kt).abs() < 1e-9);
        assert_eq!(suite.fms.source, PlanSource::Navigator);
        assert_eq!(suite.fms.plan, before.plan);
        assert_eq!(suite.fms.leg, before.leg);
        assert_eq!(suite.fms.own, before.own);
        assert!((scale(&flier) - full_scale).abs() < 1e-9);
        assert_eq!(suite.radios, radios);
        assert!(suite.can_begin_glide());
        flier.fly(0.2);
        let crew = &flier.suite.alerts.crew;
        assert!(crew.iter().all(|alert| alert.text != "GLIDE"));
        assert_eq!(ask(&mut flier, Cancel), Err(Refusal::NoSuchItem));
    }
}

#[test]
fn the_plan_of_the_display_steers_again_and_waits_as_it_did() {
    let mut flier = on_its_way();
    let theirs = flier.suite.fms.plan.clone();
    flier.send(plan(PlanCommand::Crossfill(false)));
    flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
    flier.send(plan(insert(fix("DELTA", 90.0, 9.0))));
    flier.fly(1.0);
    let ours = flier.suite.fms.own.plan.clone();
    assert_ne!(ours, theirs);
    ask(&mut flier, Activate).unwrap();
    // What waits to be sent does not take the place of the way to the airport.
    flier.send(plan(PlanCommand::Crossfill(true)));
    flier.fly(20.0);
    assert_eq!(flier.suite.fms.source, PlanSource::Navigator);
    let leg = flier.suite.fms.leg.as_ref().unwrap();
    assert_eq!(leg.to.ident(), "KTST");
    assert_eq!(flier.suite.fms.own.plan, ours);
    flier.send(plan(PlanCommand::Crossfill(false)));
    ask(&mut flier, Cancel).unwrap();
    let fms = &flier.suite.fms;
    assert_eq!(fms.source, PlanSource::Internal);
    assert_eq!((&fms.own.plan, &fms.navigator.flown.plan), (&ours, &theirs));
    flier.fly(1.0);
    assert_eq!(flier.suite.fms.navigator.flown.plan, theirs);
    // It is sent as soon as plans are shared again.
    flier.send(plan(PlanCommand::Crossfill(true)));
    assert_eq!(flier.suite.fms.navigator.flown.plan, ours);
}

#[test]
fn led_from_one_airport_to_the_next_it_still_gives_back_the_plan_of_the_crew() {
    let mut flier = on_its_way();
    let before = flier.suite.fms.clone();
    ask(&mut flier, Activate).unwrap();
    flier.world.uncharted = [(FIELD, 1.0)].into();
    let mut near = fix("KDUN", 0.0, 0.0);
    (near.kind, near.at) = (PointKind::Airport, flier.at.moved(90.0, 3.0));
    flier.world.more.push(near);
    flier.thrust = -1.8;
    assert!(flier.fly_until(120.0, |flier| destination(flier) == Some("KDUN")));
    ask(&mut flier, Cancel).unwrap();
    assert_eq!(flier.suite.fms.plan, before.plan);
    assert_eq!(flier.suite.fms.leg, before.leg);
}

#[test]
fn the_plan_cannot_be_changed_while_it_is_put_aside() {
    let mut flier = on_its_way();
    let points = flier.suite.fms.plan.clone();
    ask(&mut flier, Activate).unwrap();
    let refused = Err(Refusal::Plan(PlanRefusal::PutAside));
    let changes: Vec<PlanCommand> = vec![
        insert(fix("DELTA", 90.0, 9.0)),
        PlanCommand::Clear,
        PlanCommand::Replace(Box::new(points)),
        PlanCommand::ActivateLeg(0),
        PlanCommand::CancelDirect,
        PlanCommand::Obs(Some(90.0)),
        PlanCommand::Send,
        PlanCommand::Source(PlanSource::Internal),
        PlanCommand::Stored(StoredCommand::Activate(0)),
    ];
    for change in changes {
        let before = flier.suite.fms.clone();
        for command in [plan(change.clone()), navigator(change.clone())] {
            assert_eq!(flier.ask(command), refused, "{change:?}");
        }
        assert_eq!(flier.suite.fms, before, "{change:?}");
    }
    let before = flier.suite.fms.clone();
    let Flier { suite, world, .. } = &mut flier;
    let other = suite.fly_at_navigator_with(FlightPlan::default(), world, &mut BuiltIn);
    assert_eq!((other, &suite.fms), (refused, &before));
    let told = &flier.suite.alerts.messages[0].text;
    assert_eq!(told, "Flight plan not available in an emergency glide");
    let keep = PlanCommand::Stored(StoredCommand::New);
    assert_eq!(flier.ask(plan(keep)), Ok(()));
    assert_eq!(destination(&flier), Some("KTST"));

    // Where no airport is in reach nothing has been put aside.
    let mut flier = silent(30.0, 3_300.0, 360.0);
    ask(&mut flier, Activate).unwrap();
    assert_eq!(destination(&flier), None);
    let change = insert(fix("DELTA", 90.0, 9.0));
    assert_eq!(flier.ask(plan(change)), Ok(()));
}

#[test]
fn a_course_the_crew_chooses_ends_it_and_stays() {
    for by in [plan, navigator] {
        let mut flier = on_its_way();
        let full_scale = scale(&flier);
        ask(&mut flier, Activate).unwrap();
        flier.fly(5.0);
        let there = Box::new(fix("DELTA", 0.0, 12.0));
        flier.send(by(PlanCommand::DirectTo(there, None)));
        let suite = &flier.suite;
        assert_eq!(suite.emergency_glide.active, None);
        assert_eq!(last_sound(&flier), Sound::GlideCancelled);
        assert_eq!(suite.fms.leg.as_ref().unwrap().to.ident(), "DELTA");
        assert!(suite.fms.plan.legs.is_empty());
        assert!((scale(&flier) - full_scale).abs() < 1e-9);
        assert!(suite.afcs.is_engaged());
        let modes = (suite.afcs.lateral(), suite.afcs.vertical());
        assert_eq!(modes, (Some(Lateral::Gps), Some(Vertical::Airspeed)));
        // The autopilot flies there, and no airport is called any more.
        assert_eq!(said(&hear(&mut flier, 90.0)), []);
        let bearing = flier.suite.fms.guidance.unwrap().bearing_deg.unwrap();
        let off = crate::earth::wrap_180(flier.heading_true - bearing).abs();
        assert!(off < 5.0, "{off}");
        // What was refused is possible again.
        assert_eq!(flier.ask(plan(PlanCommand::Clear)), Ok(()));
    }
}

#[test]
fn it_ends_with_the_navigator_and_the_way_is_flown_on() {
    let mut flier = silent(9.0, 7_500.0, 90.0);
    ask(&mut flier, Activate).unwrap();
    flier.fly(30.0);
    flier.navigator = |sensed| sensed.navigator.link = NavigatorLink::Silent;
    assert_eq!(said(&hear(&mut flier, 1.0)), []);
    let suite = &flier.suite;
    assert_eq!(suite.emergency_glide.active, None);
    assert!(!suite.can_begin_glide());
    assert_eq!(suite.fms.source, PlanSource::Internal);
    assert_eq!(suite.fms.leg.as_ref().unwrap().to.ident(), "KTST");
    assert_eq!(
        (suite.afcs.lateral(), suite.afcs.vertical()),
        (Some(Lateral::Gps), Some(Vertical::Glide))
    );
    assert!(suite.afcs.is_engaged());
    assert!(scale(&flier) > 1.0, "{}", scale(&flier));
    // Nor can one be begun without it.
    assert_eq!(ask(&mut flier, Activate), Err(Refusal::NotArmed));
    // It comes back with the same way and a scale of its own.
    flier.navigator = |_| {};
    flier.fly(10.0);
    assert_eq!(flier.suite.fms.source, PlanSource::Navigator);
    let leg = flier.suite.fms.leg.as_ref().unwrap();
    assert_eq!(leg.to.ident(), "KTST");
    assert!((scale(&flier) - 1.0).abs() < 1e-9);
}

#[test]
fn it_ends_on_the_ground_without_a_word() {
    let mut flier = on_its_way();
    ask(&mut flier, Activate).unwrap();
    flier.fault = |sensed| sensed.on_ground = true;
    assert_eq!(said(&hear(&mut flier, 1.0)), []);
    assert_eq!(flier.suite.emergency_glide.active, None);
    let leg = flier.suite.fms.leg.as_ref().unwrap();
    assert_eq!(leg.to.ident(), "KTST");
}

/// What an error does to the readings.
type Fault = fn(&mut Sensed);

/// The three ways to lose what the function needs.
const LOSSES: [Fault; 3] = [
    |sensed| {
        sensed.gps = None;
        sensed.navigator.fix = None;
    },
    |sensed| sensed.air = None,
    |sensed| sensed.attitude = None,
];

#[test]
fn it_is_not_begun_without_position_air_data_or_attitude_nor_too_high() {
    for (n, loss) in LOSSES.into_iter().enumerate() {
        let mut flier = silent(7.0, 6_000.0, 90.0);
        flier.standby = false;
        flier.fault = loss;
        flier.fly(0.5);
        assert!(!flier.suite.can_begin_glide(), "{n}");
        assert_eq!(ask(&mut flier, Activate), Err(Refusal::NotArmed));
        flier.fault = |_| {};
        flier.fly(LOOKS_S);
        assert!(flier.suite.can_begin_glide(), "{n}");
    }
    let mut flier = silent(7.0, 6_000.0, 90.0);
    for (altitude_ft, possible) in [(64_900.0, true), (65_100.0, false)] {
        (flier.altitude_ft, flier.vs_fpm) = (altitude_ft, 0.0);
        flier.fly(0.1);
        assert!(flier.suite.sensed.air.is_some(), "{altitude_ft}");
        assert_eq!(flier.suite.can_begin_glide(), possible, "{altitude_ft}");
    }
}

fn failure(flier: &Flier) -> Option<GlideFailure> {
    flier.suite.emergency_glide.active.as_ref().unwrap().failure
}

#[test]
fn it_fails_with_what_it_is_worked_out_from_and_says_so_once() {
    let position = Some(GlideFailure::Position);
    let [no_position, no_air_data, no_attitude] = LOSSES;
    let errors: [(Fault, Option<GlideFailure>); 6] = [
        (no_position, position),
        // A place without an altitude is not enough.
        (
            |sensed| sensed.gps.as_mut().unwrap().altitude_ft = None,
            position,
        ),
        // The display has a position still, but the navigator leads.
        (|sensed| sensed.navigator.fix = None, position),
        (no_air_data, position),
        (
            |sensed| sensed.terrain_failed = true,
            Some(GlideFailure::Terrain),
        ),
        // The guide does not count the attitude among what it fails by.
        (no_attitude, None),
    ];
    for (n, (error, told)) in errors.into_iter().enumerate() {
        let mut flier = silent(9.0, 7_500.0, 90.0);
        flier.standby = false;
        ask(&mut flier, Activate).unwrap();
        flier.fly(5.0);
        flier.fault = error;
        flier.navigator = error;
        // Nothing else is called meanwhile.
        let calls: Vec<Sound> = told.map(|_| Sound::GlideFailed).into_iter().collect();
        assert_eq!(said(&hear(&mut flier, 20.0)), calls, "{n}");
        assert_eq!(failure(&flier), told, "{n}");
        assert_eq!(destination(&flier), Some("KTST"), "{n}");
        // It goes on behind it, with the same airport.
        flier.fault = |_| {};
        flier.navigator = |_| {};
        flier.fly(10.0);
        assert_eq!(failure(&flier), None, "{n}");
        assert_eq!(flier.suite.fms.source, PlanSource::Navigator, "{n}");
        let leg = flier.suite.fms.leg.as_ref().unwrap();
        assert_eq!(leg.to.ident(), "KTST", "{n}");
        assert!((scale(&flier) - 0.3).abs() < 1e-9, "{n}");
        ask(&mut flier, Cancel).unwrap();
    }
}

#[test]
fn it_is_not_begun_with_an_error_and_ends_in_one_as_the_crew_likes() {
    let mut flier = silent(7.0, 6_000.0, 90.0);
    flier.fault = |sensed| sensed.terrain_failed = true;
    flier.fly(0.5);
    assert_eq!(ask(&mut flier, Activate), Err(Refusal::NotArmed));
    flier.fault = |_| {};
    flier.fly(0.5);
    ask(&mut flier, Activate).unwrap();
    flier.fault = |sensed| sensed.terrain_failed = true;
    assert_eq!(said(&hear(&mut flier, 1.0)), [Sound::GlideFailed]);
    ask(&mut flier, Switch).unwrap();
    assert_eq!(last_sound(&flier), Sound::GlideCancelled);
    assert_eq!(flier.suite.emergency_glide.active, None);
}

#[test]
fn no_altitude_is_captured_until_it_is_cancelled() {
    let mut flier = silent(9.0, 7_500.0, 90.0);
    let selected = flier.altitude_ft - 1_000.0;
    flier.send(Command::Select(Select::Altitude(selected)));
    ask(&mut flier, Activate).unwrap();
    assert!(flier.fly_until(200.0, |flier| flier.altitude_ft < selected - 300.0));
    let afcs = &flier.suite.afcs;
    assert_eq!(afcs.vertical(), Some(Vertical::Glide));
    assert_eq!(afcs.vertical_armed().modes().count(), 0);
    let next = flier.altitude_ft - 1_000.0;
    flier.send(Command::Select(Select::Altitude(next)));
    flier.fly(1.0);
    assert_eq!(flier.suite.afcs.vertical_armed().modes().count(), 0);
    ask(&mut flier, Cancel).unwrap();
    let armed = |flier: &Flier| flier.suite.afcs.vertical_armed().altitude;
    assert_eq!(armed(&flier), Some(Vertical::SelectedCapture));
    let captured = |flier: &Flier| flier.suite.afcs.vertical() == Some(Vertical::SelectedCapture);
    assert!(flier.fly_until(200.0, captured));
    assert!((flier.altitude_ft - next).abs() < 300.0);
}

#[test]
fn five_hundred_feet_are_called_once_where_the_plan_ends_near() {
    // The plan leads to a heliport, which the terrain alerts call the height over.
    let near = || {
        let mut flier = silent(30.0, 3_300.0, 360.0);
        let mut pad = World::default().airport("KTST").unwrap();
        pad.point = fix("XHEL", 0.0, 0.0);
        pad.point.kind = PointKind::Airport;
        pad.point.at = flier.at.moved(0.0, 5.0);
        pad.site = Site::Heliport;
        flier.world.fields = vec![pad.clone()];
        flier.send(plan(insert(pad.point)));
        flier.fly(1.0);
        flier
    };
    let calls = |flier: &mut Flier| {
        let heard = said(&hear(flier, 330.0));
        let calls = heard.iter().filter(|sound| **sound == Sound::FiveHundred);
        calls.count()
    };
    let mut flown = near();
    flown.send(Command::Afcs(AfcsKey::Autopilot));
    flown.send(Command::Afcs(AfcsKey::Airspeed));
    assert_eq!(calls(&mut flown), 1);
    let mut glides = near();
    ask(&mut glides, Activate).unwrap();
    assert_eq!(destination(&glides), None);
    assert_eq!(calls(&mut glides), 1);
}

/// The glide belongs to the external navigator, which has a supply of its own.
#[test]
fn a_display_that_starts_again_leaves_the_glide_and_the_plan_put_aside_for_it() {
    let mut flier = on_its_way();
    ask(&mut flier, Activate).unwrap();
    flier.fly(1.0);
    let to = destination(&flier).unwrap().to_owned();
    flier.send(Command::RestartDisplay);
    flier.fly(5.0);
    assert!(!flier.suite.status.display.is_on());
    assert!(!flier.suite.afcs.is_engaged() && !flier.suite.afcs.director().is_some());
    flier.fly(30.0);
    assert!(flier.suite.status.display.is_on());
    assert_eq!(destination(&flier), Some(to.as_str()));
    let leg = flier.suite.fms.leg.as_ref().unwrap();
    assert_eq!(leg.to.ident(), to);
    ask(&mut flier, Cancel).unwrap();
    flier.fly(1.0);
    assert_eq!(flier.suite.fms.leg.as_ref().unwrap().kind, LegKind::Plan(2));
}

/// The switch is wired to the navigator. The flight director is dark with the display.
#[test]
fn the_switch_begins_and_ends_a_glide_beside_a_dark_display() {
    let mut flier = on_its_way();
    flier.send(Command::RestartDisplay);
    flier.fly(1.0);
    ask(&mut flier, Switch).unwrap();
    flier.fly(1.0);
    assert!(destination(&flier).is_some());
    let afcs = &flier.suite.afcs;
    assert_eq!(
        (afcs.is_engaged(), afcs.director().is_some()),
        (false, false)
    );
    for command in [Activate, Cancel] {
        assert_eq!(ask(&mut flier, command), Err(Refusal::UnitSilent));
    }
    ask(&mut flier, Switch).unwrap();
    assert_eq!(destination(&flier), None);
}
