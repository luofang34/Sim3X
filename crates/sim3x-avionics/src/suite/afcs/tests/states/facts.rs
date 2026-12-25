//! The facts a crew would see around the aircraft, and what can be lost of them.

use Fact::*;

use crate::sensed::{NavGuidance, Sensed};

/// Something that holds around the aircraft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Fact {
    /// The sensors and the servos work.
    Attitude,
    Heading,
    Track,
    Air,
    Position,
    Servos,
    /// There is no navigation database.
    NoNavdata,
    /// The aircraft is on the ground.
    Ground,
    /// The disconnect button is held, or the trim switch is.
    Held,
    Trims,
    /// The satellite navigator is the source, and it guides along a plan.
    GpsSource,
    Guided,
    /// The source has changed itself to the localizer; the final fix still lies ahead.
    SwitchedItself,
    Switched,
    /// The source will still do so.
    LocalizerAhead,
    /// The source is a receiver tuned to a range; it has a signal.
    Range,
    RangeHeard,
    /// The source is a receiver that hears a localizer, met on its back course.
    Localizer,
    Back,
    /// The course of the source is less than a dot away.
    Near,
    /// An approach with a glidepath lies ahead.
    GlidepathAhead,
    /// The glide slope or the glidepath of the source is received, and it is met, with the
    /// course in scale.
    Slope,
    Path,
    PathMet,
    /// A descent lies ahead, its deviation is there, in scale, and next to nothing.
    DescentAhead,
    Descent,
    DescentInScale,
    DescentMet,
    /// It belongs to the display's own plan, so it needs no lateral mode of its own.
    FreeDescent,
    /// The selected altitude is far enough below for a descent.
    Room,
    /// The crew holds a course to a waypoint.
    CourseHeld,
    /// The final approach fix is behind and the missed approach point ahead.
    PastFinal,
    /// The altitude of the descent comes before the selected one.
    TargetFirst,
    /// The installation has a key to level, a track mode, a takeoff mode, and flies the
    /// go-around itself.
    LevelKey,
    TrackMode,
    TakeoffMode,
    FliesGoAround,
}

/// The facts of a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Facts(u64);

impl Facts {
    pub(super) const fn has(self, fact: Fact) -> bool {
        self.0 & (1 << fact as u8) != 0
    }

    pub(super) const fn with(self, facts: &[Fact]) -> Self {
        let mut all = self.0;
        let mut index = 0;
        while index < facts.len() {
            all |= 1 << facts[index] as u8;
            index += 1;
        }
        Self(all)
    }

    pub(super) const fn without(self, facts: &[Fact]) -> Self {
        Self(self.0 & !Self(0).with(facts).0)
    }
}

/// What can be lost, and the facts that go with it.
type Loss = (&'static str, fn(&mut Sensed), fn(Facts) -> Facts);

pub(super) const LOSSES: [Loss; 11] = [
    ("", |_| {}, |facts| facts),
    (
        "on the ground",
        |s| s.on_ground = true,
        |facts| facts.with(&[Ground]),
    ),
    (
        "without air data",
        |s| s.air = None,
        |facts| {
            facts.without(&[
                Air,
                DescentAhead,
                Descent,
                DescentInScale,
                DescentMet,
                TargetFirst,
            ])
        },
    ),
    (
        "without attitude",
        |s| s.attitude = None,
        |facts| facts.without(&[Attitude, Heading]),
    ),
    (
        "without heading",
        |s| {
            if let Some(attitude) = &mut s.attitude {
                attitude.heading_deg = None;
            }
        },
        |facts| facts.without(&[Heading]),
    ),
    (
        "without position",
        |s| (s.gps, s.navigator.fix) = (None, None),
        |facts| {
            let descent = [Descent, DescentInScale, DescentMet, TargetFirst];
            let facts = facts.without(&[Position, Track, Path]).without(&descent);
            // What the satellites guided along has no needle left.
            if facts.has(GpsSource) {
                facts.without(&[Guided, Near, PathMet])
            } else {
                facts.without(&[Guided])
            }
        },
    ),
    (
        "without signal",
        |s| s.nav = [None, None],
        |facts| {
            if facts.has(GpsSource) {
                return facts;
            }
            // The frequency stays: nothing heard on a localizer's is not a range.
            facts.without(&[RangeHeard, Localizer, Back, Near, Slope, PathMet])
        },
    ),
    (
        "without glide slope",
        |s| {
            if let Some(signal) = &mut s.nav[0]
                && let NavGuidance::Localizer { up_deg, .. } = &mut signal.guidance
            {
                *up_deg = None;
            }
        },
        |facts| {
            if facts.has(Slope) {
                facts.without(&[Slope, PathMet])
            } else {
                facts
            }
        },
    ),
    (
        "without servos",
        |s| s.servos.available = false,
        |facts| facts.without(&[Servos]),
    ),
    (
        "button held",
        |s| s.servos.disconnect_held = true,
        |facts| facts.with(&[Held]),
    ),
    (
        "trimming",
        |s| s.servos.trim_switch = true,
        |facts| facts.with(&[Trims]),
    ),
];
