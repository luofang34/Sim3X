//! A command is done whole or refused whole.

use super::*;
use crate::checklists::ListAt;
use crate::command::{CheckCommand, VnavCommand};
use crate::demo::LOCALIZER_KHZ;
use crate::navdata::Database;
use crate::refusal::{DirectorRefusal, Refusal};
use crate::suite::afcs::{Afcs, AfcsKey, Lateral, Vertical};
use crate::suite::engine::EngineCommand;
use crate::suite::fms::{FlightPlan, PlanEdit, PlanLeg, StoredCommand};
use crate::suite::load::LoadCommand;
use crate::suite::vnav::VnavProfile;
use alloc::boxed::Box;

const KEYS: [AfcsKey; 20] = [
    AfcsKey::Autopilot,
    AfcsKey::Director,
    AfcsKey::Level,
    AfcsKey::Heading,
    AfcsKey::Track,
    AfcsKey::Navigation,
    AfcsKey::Approach,
    AfcsKey::Altitude,
    AfcsKey::VerticalSpeed,
    AfcsKey::Airspeed,
    AfcsKey::Descent,
    AfcsKey::Wheel(1),
    AfcsKey::Wheel(-1),
    AfcsKey::Bank(1),
    AfcsKey::Bank(-1),
    AfcsKey::YawDamper,
    AfcsKey::TakeoffGoAround,
    AfcsKey::Disconnect,
    AfcsKey::Protection(false),
    AfcsKey::Navigation,
];

fn profile(rate_fpm: f64) -> VnavProfile {
    VnavProfile {
        waypoint: "KTST".to_owned(),
        rate_fpm,
        altitude_ft: 1_000.0,
        above_waypoint: false,
        before_nm: 3.0,
    }
}

/// Commands that are refused somewhere: for want of a signal, a plan, a unit or a number.
fn commands() -> Vec<Command> {
    let nowhere = Box::new(point("LOST", PointKind::User, 0.0, 1.0));
    let mut broken = nowhere.clone();
    broken.at.lat_deg = f64::NAN;
    let plans = [
        PlanCommand::Edit(PlanEdit::Remove(40)),
        PlanCommand::Edit(PlanEdit::Move(40, 0)),
        PlanCommand::Edit(PlanEdit::Limit(40, None)),
        PlanCommand::ActivateLeg(40),
        PlanCommand::ActivateApproach,
        PlanCommand::VectorsToFinal,
        PlanCommand::MissedApproach,
        PlanCommand::Stored(StoredCommand::Activate(3)),
        PlanCommand::Stored(StoredCommand::Delete(3)),
        PlanCommand::Stored(StoredCommand::Edit(3, PlanEdit::Name(None))),
        PlanCommand::DirectTo(nowhere.clone(), Some(f64::NAN)),
        PlanCommand::DirectTo(nowhere, None),
        PlanCommand::Edit(PlanEdit::Insert(0, broken)),
        PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "NONE".to_owned(),
            transition: None,
            activate: true,
        },
        PlanCommand::Edit(PlanEdit::InsertAirway {
            index: 0,
            route: "V1".to_owned(),
            exit: "NONE".to_owned(),
        }),
    ];
    let others = [
        Command::Select(Select::Altitude(f64::NAN)),
        Command::Select(Select::Baro(f64::INFINITY)),
        Command::Select(Select::Course(f64::NAN)),
        Command::Select(Select::TurnCourse(1)),
        Command::Select(Select::CentreCourse),
        Command::Select(Select::HeadingToCurrent),
        Command::Select(Select::AltitudeToCurrent),
        Command::Select(Select::BaroForField),
        Command::Nav(NavCommand::Source(NavSource::Vloc(7))),
        Command::Nav(NavCommand::Bearing(9, BearingSource::Gps)),
        Command::Radio(RadioCommand::Active(TunerId::Com(0), 140_000)),
        Command::Radio(RadioCommand::Swap(TunerId::Nav(7))),
        Command::Radio(RadioCommand::Code(0o17777)),
        Command::Radio(RadioCommand::Microphone(5)),
        Command::Radio(RadioCommand::Hear(TunerId::Com(0), false)),
        Command::Vnav(VnavCommand::Capture),
        Command::Vnav(VnavCommand::Set(Some(profile(f64::NAN)))),
        Command::Check(CheckCommand::Item(ListAt::default(), 90, true)),
        Command::Load(LoadCommand::Station(90, 1.0)),
        Command::Engine(EngineCommand::FuelRemaining(f64::NAN)),
        Command::Engine(EngineCommand::CalibrateFlow(1.0)),
        Command::Engine(EngineCommand::AdjustFlow(4.0)),
    ];
    let keys = KEYS.map(Command::Afcs);
    plans
        .map(Command::Plan)
        .into_iter()
        .chain(others)
        .chain(keys)
        .collect()
}

/// With the approach armed on the localizer, or flying down its glide slope.
fn inbound(on_path: bool) -> Flier {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let tune = RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ);
    flier.send(Command::Radio(tune));
    flier.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    flier.send(Command::Afcs(AfcsKey::Approach));
    flier.fly(2.0);
    if on_path {
        flier.send(Command::Afcs(AfcsKey::Autopilot));
        flier.send(Command::Afcs(AfcsKey::Altitude));
        let met = |f: &Flier| f.suite.afcs.vertical() == Some(Vertical::Glideslope);
        assert!(flier.fly_until(1_500.0, met));
    }
    flier
}

/// With a plan and a descent, but no approach: beside the plan's course, or along it.
fn descending(along: bool) -> Flier {
    let mut flier = Flier::touring();
    let waypoint = flier.suite.fms.ahead()[0].ident().to_owned();
    let descent = VnavProfile {
        waypoint,
        before_nm: 0.0,
        ..profile(500.0)
    };
    flier.send(Command::Vnav(VnavCommand::Set(Some(descent))));
    flier.fly(1.0);
    if along {
        flier.send(Command::Afcs(AfcsKey::Navigation));
        flier.fly(1.0);
    }
    flier
}

/// With a descent ahead that cannot be flown: on the ground, with the needle on a receiver,
/// with a course held, and past the final approach fix.
fn kept_from_descending() -> [Flier; 4] {
    let mut landed = descending(true);
    landed.fault = |sensed| sensed.on_ground = true;
    let mut receiver = descending(true);
    receiver.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    let mut held = descending(true);
    held.send(Command::Plan(PlanCommand::Obs(Some(101.0))));
    let mut late = Flier::at(270.0, 8.0, 90.0);
    late.send(Command::Plan(PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: None,
        activate: false,
    }));
    late.send(Command::Plan(PlanCommand::VectorsToFinal));
    late.send(Command::Vnav(VnavCommand::Set(Some(VnavProfile {
        waypoint: "RW09".to_owned(),
        ..profile(500.0)
    }))));
    assert!(late.fly_until(300.0, |f| f.suite.fms.past_final_fix()));
    let mut fliers = [landed, receiver, held, late];
    for flier in &mut fliers {
        flier.fly(1.0);
    }
    fliers
}

/// The avionics in the conditions the commands are given in.
fn conditions() -> Vec<Flier> {
    let mut made = Vec::new();
    let level = || Flier::at(270.0, 20.0, 90.0);
    made.push(level());
    made.push(Flier::touring());
    let mut engaged = level();
    engaged.send(Command::Afcs(AfcsKey::Autopilot));
    engaged.send(Command::Afcs(AfcsKey::Altitude));
    engaged.fly(2.0);
    made.push(engaged);
    made.push(inbound(false));
    let mut unmapped = inbound(false);
    unmapped.world.missing = vec![Database::Navigation];
    unmapped.fly(6.0);
    made.push(unmapped);
    made.push(inbound(true));
    made.push(descending(false));
    made.push(descending(true));
    made.extend(kept_from_descending());
    let faults: [fn(&mut Sensed); 4] = [
        |sensed| sensed.gps = None,
        |sensed| sensed.attitude = None,
        |sensed| sensed.air = None,
        |sensed| sensed.servos.available = false,
    ];
    for fault in faults {
        let mut failed = level();
        failed.fault = fault;
        failed.fly(1.0);
        made.push(failed);
    }
    let mut steep = level();
    steep.hands = Some([80.0, 3.0]);
    steep.fly(8.0);
    made.push(steep);
    let mut starting = level();
    starting.suite.afcs = Afcs::of(&starting.suite.aircraft);
    starting.uptime_s = 1.0;
    starting.fly(1.0);
    made.push(starting);
    let mut dark = Flier::at(270.0, 20.0, 90.0);
    dark.suite = Suite::new(c172s("N12345"));
    made.push(dark);
    made
}

#[test]
fn a_refused_command_changes_nothing() {
    let mut refused = Vec::new();
    for flier in conditions() {
        for command in commands() {
            let mut suite = flier.suite.clone();
            let Err(refusal) = suite.command(command.clone(), &flier.world) else {
                continue;
            };
            refused.push(refusal);
            // The crew is told why, and that is all that has changed.
            if let Some(message) = refusal.message() {
                assert!(told(&suite, message), "{command:?} {refusal:?}");
            }
            suite.alerts = flier.suite.alerts.clone();
            assert_eq!(suite, flier.suite, "{command:?} {refusal:?}");
        }
    }
    for expected in [
        Refusal::AttitudeOrAirDataInvalid,
        Refusal::ServosUnavailable,
        Refusal::PreflightTest,
        Refusal::NotInstalled,
        Refusal::KeyInhibited,
        Refusal::NoReference,
        Refusal::NoGuidance,
        Refusal::NoVerticalProfile,
        Refusal::NoSuchRadio,
        Refusal::FrequencyOutOfRange,
        Refusal::CodeOutOfRange,
        Refusal::NoPosition,
        Refusal::NoDatabase,
        Refusal::NoSuchWaypoint,
        Refusal::AirwayNotJoined,
        Refusal::NoSuchProcedure,
        Refusal::NoApproach,
        Refusal::NoMissedApproach,
        Refusal::NoSuchPlan,
        Refusal::ValueOutOfRange,
        Refusal::NothingMeasured,
        Refusal::NoSuchItem,
        Refusal::Director(DirectorRefusal::AutopilotEngaged),
        Refusal::Director(DirectorRefusal::Off),
        Refusal::Director(DirectorRefusal::NothingToAdjust),
        Refusal::Director(DirectorRefusal::NoPath),
        Refusal::Director(DirectorRefusal::NotOnGps),
        Refusal::Director(DirectorRefusal::OnApproachPath),
        Refusal::Director(DirectorRefusal::TooSteep),
        Refusal::Director(DirectorRefusal::OnGround),
        Refusal::Director(DirectorRefusal::SourceNotGps),
        Refusal::Director(DirectorRefusal::CourseHeld),
        Refusal::Director(DirectorRefusal::PastFinalFix),
    ] {
        assert!(refused.contains(&expected), "nothing gave {expected:?}");
    }
}

#[test]
fn a_command_finds_what_the_one_before_it_changed() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.send(Command::Plan(PlanCommand::Clear));
    let nav = Command::Afcs(AfcsKey::Navigation);
    assert_eq!(flier.ask(nav.clone()), Err(Refusal::NoGuidance));
    let mut plan = FlightPlan::default();
    for bearing in [270.0, 90.0] {
        let place = point("PNT", PointKind::User, bearing, 30.0);
        plan.legs.push(PlanLeg::to(place));
    }
    let replace = PlanCommand::Replace(Box::new(plan));
    assert_eq!(flier.ask(Command::Plan(replace)), Ok(()));
    assert_eq!(flier.ask(nav), Ok(()));
    let afcs = &flier.suite.afcs;
    assert!(afcs.lateral() == Some(Lateral::Gps) || afcs.lateral_armed() == Some(Lateral::Gps));
}
