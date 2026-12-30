//! The autopilot in the whole of the avionics, in flights that meet everything it does: every mode,
//! armed and flown, every loss, every limit and every push.
//!
//! How it flies them to the bit is held in the core, where the autopilot is, by the recordings of
//! what it was given in these flights.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Debug;
use std::thread;

use super::super::{Disconnected, Reference, ServoTest, TrimShown};
use crate::command::Command;
use crate::demo::{Flier, STEP_S};
use crate::suite::afcs::AfcsKey;

mod scripts;

use scripts::FLIGHTS;

/// What has to be met, one flight or another, by the name of each thing that is looked at.
const TO_MEET: [(&str, &str); 25] = [
    (
        "bank",
        "Roll Heading Track Gps Vor Localizer BackCourse Level Takeoff GoAround",
    ),
    (
        "pitch",
        "Pitch SelectedCapture DescentCapture Altitude VerticalSpeed Airspeed Glide Descent \
         Glidepath Glideslope Level Takeoff GoAround",
    ),
    ("bank armed", "no Gps Vor Localizer BackCourse"),
    (
        "altitude armed",
        "no SelectedCapture DescentCapture Altitude",
    ),
    ("path armed", "no Glidepath Glideslope"),
    ("descent armed", "false true"),
    ("keeps", "no Pitch Altitude VerticalSpeed Airspeed"),
    ("bank lost", "no Heading Track Gps Vor Localizer BackCourse"),
    (
        "pitch lost",
        "no Altitude VerticalSpeed Airspeed Descent Glidepath Glideslope",
    ),
    ("disconnected", "no by-hand by-itself"),
    ("undamped", "no by-hand by-itself"),
    ("beyond", "no Slowest Fastest"),
    ("engaged", "false true"),
    ("yaw damped", "false true"),
    ("tests its servos", "false true"),
    ("trim failed", "false true"),
    ("switch trims", "false true"),
    ("trims by itself", "false true"),
    ("waits for a lower altitude", "false true"),
    ("watches", "false true"),
    ("protection on", "false true"),
    ("pushes the bank", "false true"),
    ("pushes the pitch", "false true"),
    ("asks for an attitude", "false true"),
    ("on the missed approach", "false true"),
];

/// Told of each thing by its name, and of what it is.
type Tell<'a> = &'a mut dyn FnMut(&'static str, String);

fn word(what: impl Debug) -> String {
    format!("{what:?}")
}

fn or_no(what: Option<impl Debug>) -> String {
    what.map_or_else(|| "no".into(), word)
}

fn ended(how: Option<Disconnected>) -> String {
    let ended = |how: Disconnected| {
        if how.by_itself {
            "by-itself"
        } else {
            "by-hand"
        }
    };
    how.map_or("no", ended).into()
}

/// The number is another in every flight, what kind it is of is not.
const fn kind(kept: Reference) -> &'static str {
    match kept {
        Reference::Pitch(_) => "Pitch",
        Reference::Altitude(_) => "Altitude",
        Reference::VerticalSpeed(_) => "VerticalSpeed",
        Reference::Airspeed(_) => "Airspeed",
    }
}

fn look_at(flier: &Flier, tell: Tell<'_>) {
    let afcs = &flier.suite.afcs;
    let (shown, servos) = (afcs.shown(), afcs.servo_commands());
    if let Some(on) = shown.director {
        let (armed, flashing) = (on.vertical_armed, on.flashing);
        tell("bank", word(on.lateral));
        tell("pitch", word(on.vertical));
        tell("bank armed", or_no(on.lateral_armed));
        tell("altitude armed", or_no(armed.altitude));
        tell("path armed", or_no(armed.path));
        tell("descent armed", word(armed.descent));
        tell("keeps", on.reference.map_or("no", kind).into());
        tell(
            "bank lost",
            or_no(flashing.lost_lateral.map(|lost| lost.mode)),
        );
        tell(
            "pitch lost",
            or_no(flashing.lost_vertical.map(|lost| lost.mode)),
        );
        tell("asks for an attitude", word(on.commands.is_some()));
    }
    tell("disconnected", ended(shown.disconnected));
    tell("undamped", ended(shown.yaw_undamped));
    tell("beyond", or_no(shown.speed.beyond));
    for (name, holds) in [
        ("engaged", shown.is_engaged),
        ("yaw damped", shown.is_yaw_damped),
        ("tests its servos", shown.servos.test == ServoTest::Runs),
        ("trim failed", shown.servos.trim == TrimShown::Failed),
        ("switch trims", !servos.trim_dead),
        ("trims by itself", !servos.auto_trim_dead),
        ("waits for a lower altitude", shown.waits_for_lower_altitude),
        ("watches", shown.protection.watches),
        ("protection on", shown.protection.is_on),
        ("pushes the bank", servos.push.roll.is_some()),
        ("pushes the pitch", servos.push.pitch.is_some()),
        ("on the missed approach", flier.suite.fms.on_missed()),
    ] {
        tell(name, word(holds));
    }
}

/// An aircraft in flight, and what has been met in it.
struct Flight {
    name: &'static str,
    flier: Flier,
    met: BTreeSet<(&'static str, String)>,
}

impl Flight {
    fn look(&mut self) {
        let Self { flier, met, .. } = self;
        look_at(flier, &mut |name, what| {
            met.insert((name, what));
        });
    }

    fn send(&mut self, command: Command) {
        self.flier.send(command);
        self.look();
    }

    fn press(&mut self, keys: &[AfcsKey]) {
        for key in keys {
            self.send(Command::Afcs(*key));
        }
    }

    fn step(&mut self) {
        self.flier.fly(STEP_S);
        self.look();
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
        let modes = (afcs.lateral(), afcs.vertical());
        let height_ft = self.flier.altitude_ft;
        panic!("{name}: still {modes:?} at {height_ft:.0} ft after {seconds} s of waiting");
    }
}

const STEPS_A_SECOND: u32 = (1.0 / STEP_S) as u32;

/// A flight by its name, how it begins, and what is done in it.
struct Script {
    name: &'static str,
    from: fn() -> Flier,
    flown: fn(&mut Flight),
}

impl Script {
    /// What is met in it.
    fn fly(&self) -> BTreeSet<(&'static str, String)> {
        let mut flight = Flight {
            name: self.name,
            flier: (self.from)(),
            met: BTreeSet::new(),
        };
        (self.flown)(&mut flight);
        flight.met
    }
}

#[test]
fn the_flights_meet_all_that_the_autopilot_does() {
    let met: BTreeSet<(&str, String)> = thread::scope(|scope| {
        let flights = FLIGHTS
            .each_ref()
            .map(|script| (script.name, scope.spawn(|| script.fly())));
        let met = flights.map(|(name, flight)| flight.join().expect(name));
        met.into_iter().flatten().collect()
    });
    let never: Vec<_> = TO_MEET
        .iter()
        .flat_map(|(name, all)| {
            all.split_whitespace()
                .map(|what| (*name, String::from(what)))
        })
        .filter(|one| !met.contains(one))
        .collect();
    assert!(never.is_empty(), "the flights never have {never:?}");
}
