//! The autopilot bit for bit: a change of its code that is to change nothing for the crew leaves
//! each sum in here as it is.
//!
//! Sums are taken over what the autopilot shows and asks for, and over where the aircraft then
//! is, at every step of a flight and after every key. So the first difference changes the rest
//! of a sum. Where one differs, this prints every step of all flights:
//!
//! ```text
//! cargo test -p sim3x-avionics --lib -- --ignored --exact suite::afcs::tests::bits::every_row > rows
//! ```
//!
//! Run at both versions, and compared by `cmp` or `diff`, it names the first step that differs
//! and what does in it. A flight goes by the plan and the receivers too, so a change of theirs
//! can change a sum as well. The first step that differs then has other places or courses, and
//! the same modes.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;
use std::io::Write as _;
use std::thread;

use super::super::{Afcs, ArmedDescent, Commands, Disconnect, Lateral, Push, SpeedLimit, Vertical};
use crate::command::Command;
use crate::demo::{Flier, STEP_S};
use crate::refusal::{DirectorRefusal, Refusal};
use crate::suite::afcs::AfcsKey;

mod flights;

use flights::FLIGHTS;

/// Told of each value by its name and its bits.
type Tell<'a> = &'a mut dyn FnMut(&'static str, u64);

/// Sums over bits in their order (FNV-1a, 64 bits): one over all but the timers, and one over the
/// timers, which are the values whose names end in `_s`. So a timer that is kept in another way
/// can be told from a flight that is flown in another way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sums {
    pub(super) flown: u64,
    pub(super) timers: u64,
}

impl Default for Sums {
    fn default() -> Self {
        let begun = 0xcbf2_9ce4_8422_2325;
        Self {
            flown: begun,
            timers: begun,
        }
    }
}

impl Sums {
    pub(super) fn add(&mut self, name: &'static str, bits: u64) {
        let sum = if name.ends_with("_s") {
            &mut self.timers
        } else {
            &mut self.flown
        };
        for byte in bits.to_le_bytes() {
            *sum = (*sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// What stands for "none": bits that no calculation gives.
const NONE: u64 = u64::MAX;

fn number(value: Option<f64>) -> u64 {
    value.map_or(NONE, f64::to_bits)
}

/// The figures of the modes and the refusals are of this test, so that these can be renamed or
/// moved.
const fn lateral(mode: Lateral) -> u64 {
    match mode {
        Lateral::Roll => 1,
        Lateral::Heading => 2,
        Lateral::Track => 3,
        Lateral::Gps => 4,
        Lateral::Vor => 5,
        Lateral::Localizer => 6,
        Lateral::BackCourse => 7,
        Lateral::Level => 8,
        Lateral::Takeoff => 9,
        Lateral::GoAround => 10,
    }
}

const fn vertical(mode: Vertical) -> u64 {
    match mode {
        Vertical::Pitch => 1,
        Vertical::SelectedCapture => 2,
        Vertical::ProfileCapture => 3,
        Vertical::Altitude => 4,
        Vertical::VerticalSpeed => 5,
        Vertical::Airspeed => 6,
        Vertical::Glide => 7,
        Vertical::Profile => 8,
        Vertical::Glidepath => 9,
        Vertical::Glideslope => 10,
        Vertical::Level => 11,
        Vertical::Takeoff => 12,
        Vertical::GoAround => 13,
    }
}

/// Why the autopilot refuses a key.
pub(super) fn refusal(why: Refusal) -> u64 {
    match why {
        Refusal::AttitudeOrAirDataInvalid => 1,
        Refusal::ServosUnavailable => 2,
        Refusal::PreflightTest => 3,
        Refusal::NotInstalled => 4,
        Refusal::NoGuidance => 5,
        Refusal::NoVerticalProfile => 6,
        Refusal::NoPosition => 7,
        Refusal::NoDatabase => 8,
        Refusal::Director(why) => match why {
            DirectorRefusal::AutopilotEngaged => 9,
            DirectorRefusal::Off => 10,
            DirectorRefusal::NothingToAdjust => 11,
            DirectorRefusal::NoPath => 12,
            DirectorRefusal::NotOnGps => 13,
            DirectorRefusal::NoVerticalPath => 14,
            DirectorRefusal::OnApproachPath => 15,
            DirectorRefusal::OnGround => 16,
            DirectorRefusal::SourceNotGps => 17,
            DirectorRefusal::CourseHeld => 18,
            DirectorRefusal::PastFinalFix => 19,
            DirectorRefusal::DeadReckoning => 20,
            DirectorRefusal::ParallelTrack => 21,
            DirectorRefusal::TooSteep => 22,
        },
        other => panic!("{other:?} is no refusal of the autopilot"),
    }
}

fn alert(name: [&'static str; 2], alert: Option<Disconnect>, tell: Tell<'_>) {
    let (kind, since_s) = match alert {
        None => (0, None),
        Some(Disconnect::Manual(since_s)) => (1, Some(since_s)),
        Some(Disconnect::Automatic) => (2, None),
    };
    tell(name[0], kind);
    tell(name[1], number(since_s));
}

fn attitude(names: [&'static str; 2], asked: Option<Commands>, tell: Tell<'_>) {
    tell(names[0], number(asked.map(|asked| asked.roll_deg)));
    tell(names[1], number(asked.map(|asked| asked.pitch_deg)));
}

fn push(names: [&'static str; 2], push: Option<Push>, tell: Tell<'_>) {
    tell(names[0], number(push.map(|push| push.toward_deg)));
    tell(names[1], number(push.map(|push| push.strength)));
}

/// Everything of the autopilot that others read.
pub(super) fn of_autopilot(afcs: &Afcs, tell: Tell<'_>) {
    for (name, holds) in [
        ("director", afcs.director),
        ("engaged", afcs.engaged),
        ("yaw_damper", afcs.yaw_damper),
        ("testing", afcs.testing),
        ("attitude_valid", afcs.attitude_valid),
        ("servos_ready", afcs.servos_ready),
        ("trim_ready", afcs.trim_ready),
        ("on_ground", afcs.on_ground),
        ("protection_on", afcs.protection.enabled),
        ("protection_armed", afcs.protection.armed),
    ] {
        tell(name, holds.into());
    }
    tell("lateral", lateral(afcs.lateral));
    tell("vertical", vertical(afcs.vertical));
    tell("lateral_armed", afcs.lateral_armed.map_or(0, lateral));
    tell("altitude_armed", afcs.altitude_armed.map_or(0, vertical));
    tell("path_armed", afcs.path_armed.map_or(0, vertical));
    let descent = match afcs.descent_armed {
        None => 0,
        Some(ArmedDescent::InScale) => 1,
        Some(ArmedDescent::Interrupted) => 2,
        Some(ArmedDescent::Crossing) => 3,
    };
    tell("descent_armed", descent);
    let kept = afcs.reference;
    for (name, value) in [
        ("roll_deg", kept.roll_deg),
        ("pitch_deg", kept.pitch_deg),
        ("altitude_ft", kept.altitude_ft),
        ("altitude_begun_ft", kept.altitude_begun_ft),
        ("vs_fpm", kept.vs_fpm),
        ("ias_kt", kept.ias_kt),
        ("lateral_s", afcs.flashing.lateral_s),
        ("vertical_s", afcs.flashing.vertical_s),
        ("reference_s", afcs.flashing.reference_s),
    ] {
        tell(name, value.to_bits());
    }
    let (lost, left_s) = afcs.flashing.lost_lateral.unzip();
    tell("lost_lateral", lost.map_or(0, lateral));
    tell("lost_lateral_s", number(left_s));
    let (lost, left_s) = afcs.flashing.lost_vertical.unzip();
    tell("lost_vertical", lost.map_or(0, vertical));
    tell("lost_vertical_s", number(left_s));
    attitude(["asked_roll_deg", "asked_pitch_deg"], afcs.commands, tell);
    alert(["disconnected", "disconnected_s"], afcs.disconnect, tell);
    alert(["undamped", "undamped_s"], afcs.yaw_disconnect, tell);
    let limit = match afcs.limit {
        None => 0,
        Some(SpeedLimit::Minimum) => 1,
        Some(SpeedLimit::Maximum) => 2,
    };
    tell("limit", limit);
    let servos = afcs.servo_commands();
    attitude(["servo_roll_deg", "servo_pitch_deg"], servos.follow, tell);
    push(["push_roll_deg", "push_roll"], servos.push.roll, tell);
    push(["push_pitch_deg", "push_pitch"], servos.push.pitch, tell);
    tell("trim_dead", servos.trim_dead.into());
    tell("auto_trim_dead", servos.auto_trim_dead.into());
}

/// The autopilot, what the avionics make of it, and where the aircraft is.
fn of_flight(flier: &Flier, tell: Tell<'_>) {
    let suite = &flier.suite;
    of_autopilot(&suite.afcs, tell);
    let waits = suite.afcs.waits_for_lower_altitude(&suite.situation());
    tell("waits", waits.into());
    tell("watches", suite.protection_watches().into());
    tell("missed", suite.fms.on_missed().into());
    tell("sounds", suite.alerts.last_serial().into());
    for (name, value) in [
        ("plan_turn_deg", suite.gps_turn_deg()),
        ("bug_deg", Some(suite.selections.heading_deg)),
        ("bug_turn_deg", Some(suite.selections.heading_turn_deg)),
        ("north_deg", Some(flier.at.lat_deg)),
        ("east_deg", Some(flier.at.lon_deg)),
        ("height_ft", Some(flier.altitude_ft)),
        ("heading_deg", Some(flier.heading_true)),
        ("bank_deg", Some(flier.roll_deg)),
        ("nose_deg", Some(flier.pitch_deg)),
        ("tas_kt", Some(flier.tas_kt)),
        ("climb_fpm", Some(flier.vs_fpm)),
    ] {
        tell(name, number(value));
    }
}

/// An aircraft in flight, and who looks at it after each step and each command.
struct Flight<'a> {
    name: &'static str,
    flier: Flier,
    look: &'a mut dyn FnMut(&Flier),
}

impl Flight<'_> {
    fn send(&mut self, command: Command) {
        self.flier.send(command);
        (self.look)(&self.flier);
    }

    fn press(&mut self, keys: &[AfcsKey]) {
        for key in keys {
            self.send(Command::Afcs(*key));
        }
    }

    fn step(&mut self) {
        self.flier.fly(STEP_S);
        (self.look)(&self.flier);
    }

    fn fly(&mut self, seconds: u32) {
        for _ in 0..seconds * STEPS_A_SECOND {
            self.step();
        }
    }

    /// Flies until `done`, which has to come within `seconds`: a flight in which it does not
    /// come is another one than its name says.
    fn fly_until(&mut self, seconds: u32, done: impl Fn(&Flier) -> bool) {
        for _ in 0..seconds * STEPS_A_SECOND {
            if done(&self.flier) {
                return;
            }
            self.step();
        }
        let (name, afcs) = (self.name, &self.flier.suite.afcs);
        let modes = (afcs.lateral, afcs.vertical);
        let height_ft = self.flier.altitude_ft;
        panic!("{name}: still {modes:?} at {height_ft:.0} ft after {seconds} s of waiting");
    }
}

const STEPS_A_SECOND: u32 = (1.0 / STEP_S) as u32;

/// A flight by its name, how it begins, and what is done in it.
struct Script {
    name: &'static str,
    from: fn() -> Flier,
    flown: fn(&mut Flight<'_>),
    /// Of all but the timers, and of the timers.
    sums: [u64; 2],
}

impl Script {
    fn fly(&self, look: &mut dyn FnMut(&Flier)) {
        let flier = (self.from)();
        let name = self.name;
        (self.flown)(&mut Flight { name, flier, look });
    }

    /// Its sums, how often it was looked at, and which small numbers each value has had.
    fn sum_up(&self) -> ([u64; 2], u32, BTreeSet<(&'static str, u64)>) {
        let (mut sums, mut looks, mut met) = (Sums::default(), 0_u32, BTreeSet::new());
        self.fly(&mut |flier| {
            looks += 1;
            of_flight(flier, &mut |name, bits| {
                sums.add(name, bits);
                if bits < 16 {
                    met.insert((name, bits));
                }
            });
        });
        ([sums.flown, sums.timers], looks, met)
    }
}

/// What each flight comes to, and all that was met on the way: how much the sums stand for.
#[test]
fn the_flights_come_out_bit_for_bit() {
    let flown = thread::scope(|scope| {
        let flights = FLIGHTS.each_ref().map(|script| {
            let thread = scope.spawn(|| script.sum_up());
            (script, thread)
        });
        flights.map(|(script, thread)| (script, thread.join()))
    });
    let (mut met, mut wrong) = (BTreeSet::new(), Vec::new());
    for (script, flown) in flown {
        let (sums, looks, has) = flown.expect(script.name);
        met.extend(has);
        if sums != script.sums {
            wrong.push((script.name, looks, sums.map(|sum| format!("{sum:#018x}"))));
        }
    }
    let modes = |name, all: &[u64]| {
        let missing = all.iter().filter(|mode| !met.contains(&(name, **mode)));
        missing.map(|mode| (name, *mode)).collect::<Vec<_>>()
    };
    let never: Vec<_> = [
        modes("lateral", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
        modes("vertical", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]),
        modes("lateral_armed", &[0, 4, 5, 6, 7]),
        modes("altitude_armed", &[0, 2, 3, 4]),
        modes("path_armed", &[0, 9, 10]),
        modes("descent_armed", &[0, 1, 2, 3]),
        modes("lost_lateral", &[0, 2, 3, 4, 5, 6, 7]),
        modes("lost_vertical", &[0, 4, 5, 6, 8, 9, 10]),
        modes("disconnected", &[0, 1, 2]),
        modes("undamped", &[0, 1, 2]),
        modes("limit", &[0, 1, 2]),
        ["engaged", "yaw_damper", "testing", "on_ground", "missed"]
            .iter()
            .flat_map(|name| modes(name, &[0, 1]))
            .collect(),
        [
            "trim_dead",
            "auto_trim_dead",
            "waits",
            "watches",
            "protection_on",
        ]
        .iter()
        .flat_map(|name| modes(name, &[0, 1]))
        .collect(),
    ]
    .concat();
    assert!(never.is_empty(), "the flights never have {never:?}");
    assert!(wrong.is_empty(), "other sums: {wrong:#?}");
}

#[test]
#[ignore = "prints every step of every flight, to compare two versions"]
fn every_row() {
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for script in &FLIGHTS {
        let mut looks = 0_u32;
        script.fly(&mut |flier| {
            looks += 1;
            let mut row = String::new();
            of_flight(flier, &mut |name, bits| {
                write!(row, " {name}={bits:x}").unwrap();
            });
            writeln!(out, "{} {looks}{row}", script.name).unwrap();
        });
    }
}
