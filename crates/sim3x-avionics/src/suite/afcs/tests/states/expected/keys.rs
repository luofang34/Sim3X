//! The table of keys. A row names the page of the guide it comes from; the first row of a
//! key that fits holds.

use super::super::super::super::{AfcsKey, Lateral, Vertical};
use super::super::facts::Fact::*;
use super::super::facts::Facts;
use super::{Alert, LOC, Modes, course_given};
use crate::refusal::{DirectorRefusal, Refusal};
use Lateral::{GoAround, Gps, Heading as Hdg, Level, Roll, Takeoff, Track as Trk};
use Vertical::{Glidepath, Glideslope, Pitch};

mod descent;

/// What a key does.
enum Does {
    Changes(fn(&mut Modes, Facts)),
    Refuses(Refusal),
}

/// A row of the table of keys.
struct Row {
    key: AfcsKey,
    /// The page of the guide.
    page: u16,
    when: fn(&Modes, Facts) -> bool,
    does: Does,
}

const fn row(key: AfcsKey, page: u16, when: fn(&Modes, Facts) -> bool, does: Does) -> Row {
    Row {
        key,
        page,
        when,
        does,
    }
}

const fn refuses(why: DirectorRefusal) -> Does {
    Does::Refuses(Refusal::Director(why))
}

const fn approach_given(facts: Facts) -> bool {
    facts.has(Localizer) || facts.has(LocalizerAhead) || facts.has(GlidepathAhead)
}

/// The source has a course: there is a needle, and a heading to tell the localizer's front
/// from its back.
const fn has_course(facts: Facts) -> bool {
    if facts.has(GpsSource) {
        facts.has(Guided)
    } else {
        facts.has(RangeHeard) || (facts.has(Localizer) && facts.has(Heading))
    }
}

const NO_DATA: Does = Does::Refuses(Refusal::AttitudeOrAirDataInvalid);

const fn no_attitude(_: &Modes, facts: Facts) -> bool {
    !facts.has(Attitude)
}

const fn no_air(_: &Modes, facts: Facts) -> bool {
    !facts.has(Attitude) || !facts.has(Air)
}

const fn always(_: &Modes, _: Facts) -> bool {
    true
}

const fn off(modes: &Modes, _: Facts) -> bool {
    !modes.director
}

/// Neither servos nor a released button: the autopilot cannot engage.
const fn powerless(_: &Modes, facts: Facts) -> bool {
    !facts.has(Servos) || facts.has(Held)
}

const KEYS: &[Row] = &[
    row(AfcsKey::Protection, 285, always, Does::Changes(|_, _| {})),
    row(
        AfcsKey::Acknowledge,
        300,
        always,
        Does::Changes(|m, _| m.alert = Alert::None),
    ),
    row(
        AfcsKey::Disconnect,
        299,
        |m, _| m.engaged,
        Does::Changes(|m, _| (m.engaged, m.alert) = (false, Alert::ByHand)),
    ),
    row(
        AfcsKey::Disconnect,
        299,
        always,
        Does::Changes(|m, _| m.alert = Alert::None),
    ),
    // The autopilot.
    row(
        AfcsKey::Autopilot,
        299,
        |m, f| m.engaged && !no_air(m, f),
        Does::Changes(|m, _| (m.engaged, m.alert) = (false, Alert::ByHand)),
    ),
    row(
        AfcsKey::Autopilot,
        299,
        |m, f| m.alert != Alert::None && (no_air(m, f) || powerless(m, f)),
        Does::Changes(|m, _| m.alert = Alert::None),
    ),
    row(AfcsKey::Autopilot, 300, no_air, NO_DATA),
    row(
        AfcsKey::Autopilot,
        300,
        powerless,
        Does::Refuses(Refusal::ServosUnavailable),
    ),
    row(
        AfcsKey::Autopilot,
        299,
        always,
        Does::Changes(|m, _| (m.director, m.engaged, m.alert) = (true, true, Alert::None)),
    ),
    row(AfcsKey::Level, 332, no_air, NO_DATA),
    row(
        AfcsKey::Level,
        296,
        |_, f| !f.has(LevelKey),
        Does::Refuses(Refusal::NotInstalled),
    ),
    row(
        AfcsKey::Level,
        332,
        |m, f| !m.engaged && powerless(m, f),
        Does::Refuses(Refusal::ServosUnavailable),
    ),
    row(
        AfcsKey::Level,
        332,
        always,
        Does::Changes(|m, _| {
            m.alert = if m.engaged { m.alert } else { Alert::None };
            (m.director, m.engaged) = (true, true);
            m.disarm();
            (m.lateral, m.vertical) = (Level, Vertical::Level);
        }),
    ),
    // The director.
    row(AfcsKey::Director, 303, no_attitude, NO_DATA),
    row(
        AfcsKey::Director,
        296,
        |m, _| m.engaged,
        refuses(DirectorRefusal::AutopilotEngaged),
    ),
    row(
        AfcsKey::Director,
        296,
        off,
        Does::Changes(|m, _| m.director = true),
    ),
    row(
        AfcsKey::Director,
        296,
        always,
        Does::Changes(|m, _| m.turn_off()),
    ),
    row(AfcsKey::YawDamper, 296, no_attitude, NO_DATA),
    row(
        AfcsKey::YawDamper,
        296,
        always,
        Does::Refuses(Refusal::NotInstalled),
    ),
    row(AfcsKey::TakeoffGoAround, 303, no_attitude, NO_DATA),
    row(
        AfcsKey::TakeoffGoAround,
        317,
        |_, f| f.has(Ground) && !f.has(TakeoffMode),
        Does::Refuses(Refusal::NotInstalled),
    ),
    row(
        AfcsKey::TakeoffGoAround,
        317,
        always,
        Does::Changes(|m, f| {
            m.director = true;
            if m.engaged && !f.has(Ground) && !f.has(FliesGoAround) {
                (m.engaged, m.alert) = (false, Alert::ByHand);
            }
            m.disarm();
            (m.lateral, m.vertical) = if f.has(Ground) {
                (Takeoff, Vertical::Takeoff)
            } else {
                (GoAround, Vertical::GoAround)
            };
        }),
    ),
    // The lateral modes.
    row(
        AfcsKey::Heading,
        303,
        |m, f| no_attitude(m, f) || (!f.has(Heading) && m.lateral != Hdg),
        NO_DATA,
    ),
    row(
        AfcsKey::Heading,
        319,
        always,
        Does::Changes(|m, _| {
            m.director = true;
            m.lateral = if m.lateral == Hdg { Roll } else { Hdg };
        }),
    ),
    row(AfcsKey::Track, 303, no_attitude, NO_DATA),
    row(
        AfcsKey::Track,
        296,
        |_, f| !f.has(TrackMode),
        Does::Refuses(Refusal::NotInstalled),
    ),
    row(
        AfcsKey::Track,
        303,
        |m, f| !f.has(Track) && m.lateral != Trk,
        Does::Refuses(Refusal::NoPosition),
    ),
    row(
        AfcsKey::Track,
        320,
        always,
        Does::Changes(|m, _| {
            m.director = true;
            m.lateral = if m.lateral == Trk { Roll } else { Trk };
        }),
    ),
    row(AfcsKey::Nav, 303, no_attitude, NO_DATA),
    row(
        AfcsKey::Nav,
        296,
        |m, _| m.on_a_path(),
        Does::Changes(|m, _| m.leave_path()),
    ),
    row(
        AfcsKey::Nav,
        296,
        |m, _| m.lateral_armed.is_some(),
        Does::Changes(|m, _| m.lateral_armed = None),
    ),
    row(
        AfcsKey::Nav,
        302,
        |m, _| m.on_a_course(),
        Does::Changes(|m, _| m.lateral = Roll),
    ),
    row(
        AfcsKey::Nav,
        321,
        |_, f| !f.has(GpsSource) && !f.has(Position),
        Does::Refuses(Refusal::NoPosition),
    ),
    row(
        AfcsKey::Nav,
        325,
        |_, f| !f.has(GpsSource) && f.has(NoNavdata),
        Does::Refuses(Refusal::NoDatabase),
    ),
    row(
        AfcsKey::Nav,
        321,
        |_, f| !has_course(f),
        Does::Refuses(Refusal::NoGuidance),
    ),
    row(AfcsKey::Nav, 321, always, Does::Changes(navigates)),
    row(AfcsKey::Approach, 303, no_attitude, NO_DATA),
    row(
        AfcsKey::Approach,
        302,
        |m, _| m.on_a_path(),
        Does::Changes(|m, _| {
            // The course flown until the localizer is met is not the approach's.
            let leads = m.lateral_armed == Some(LOC);
            m.leave_path();
            m.lateral_armed = None;
            if m.on_a_course() && !leads {
                m.lateral = Roll;
            }
        }),
    ),
    row(
        AfcsKey::Approach,
        296,
        |m, f| !approach_given(f) && m.approach_course.is_some(),
        Does::Changes(|m, _| {
            if m.lateral_armed == m.approach_course {
                m.lateral_armed = None;
            } else {
                m.lateral = Roll;
            }
            m.approach_course = None;
        }),
    ),
    row(
        AfcsKey::Approach,
        326,
        |m, f| !approach_given(f) && m.on_a_course(),
        refuses(DirectorRefusal::NoPath),
    ),
    row(
        AfcsKey::Approach,
        325,
        |_, f| !f.has(GpsSource) && !f.has(Position) && !approach_given(f),
        Does::Refuses(Refusal::NoPosition),
    ),
    row(
        AfcsKey::Approach,
        325,
        |_, f| !f.has(GpsSource) && f.has(NoNavdata) && !approach_given(f),
        Does::Refuses(Refusal::NoDatabase),
    ),
    row(
        AfcsKey::Approach,
        321,
        |_, f| !has_course(f) && !f.has(Localizer),
        Does::Refuses(Refusal::NoGuidance),
    ),
    row(
        AfcsKey::Approach,
        316,
        |_, f| approach_given(f) && !f.has(Position),
        Does::Refuses(Refusal::NoPosition),
    ),
    row(
        AfcsKey::Approach,
        325,
        |_, f| f.has(Localizer) && f.has(NoNavdata),
        Does::Refuses(Refusal::NoDatabase),
    ),
    row(
        AfcsKey::Approach,
        303,
        |m, f| approach_given(f) && no_air(m, f),
        NO_DATA,
    ),
    row(
        AfcsKey::Approach,
        326,
        |_, f| !approach_given(f),
        Does::Changes(|m, f| {
            navigates(m, f);
            m.approach_course = Some(course_given(f));
        }),
    ),
    row(AfcsKey::Approach, 316, always, Does::Changes(approaches)),
    // The vertical modes.
    row(AfcsKey::Altitude, 303, no_air, NO_DATA),
    row(
        AfcsKey::Altitude,
        309,
        always,
        Does::Changes(|m, _| chooses(m, Vertical::Altitude)),
    ),
    row(AfcsKey::VerticalSpeed, 303, no_air, NO_DATA),
    row(
        AfcsKey::VerticalSpeed,
        310,
        always,
        Does::Changes(|m, _| chooses(m, Vertical::VerticalSpeed)),
    ),
    row(AfcsKey::Airspeed, 303, no_air, NO_DATA),
    row(
        AfcsKey::Airspeed,
        311,
        always,
        Does::Changes(|m, _| chooses(m, Vertical::Airspeed)),
    ),
    // The references.
    row(AfcsKey::Wheel(0), 303, no_attitude, NO_DATA),
    row(AfcsKey::Wheel(0), 296, off, refuses(DirectorRefusal::Off)),
    row(
        AfcsKey::Wheel(0),
        305,
        |m, _| {
            matches!(
                m.vertical,
                Pitch | Vertical::Altitude | Vertical::VerticalSpeed | Vertical::Airspeed
            )
        },
        Does::Changes(|_, _| {}),
    ),
    row(
        AfcsKey::Wheel(0),
        305,
        always,
        refuses(DirectorRefusal::NothingToAdjust),
    ),
    row(AfcsKey::Bank(0), 303, no_attitude, NO_DATA),
    row(AfcsKey::Bank(0), 319, off, refuses(DirectorRefusal::Off)),
    // Everything here flies with its wings level, where no bank is kept.
    row(
        AfcsKey::Bank(0),
        319,
        always,
        refuses(DirectorRefusal::NothingToAdjust),
    ),
];

/// The course of the source, active within a dot and armed further off (p. 321).
fn navigates(modes: &mut Modes, facts: Facts) {
    modes.director = true;
    modes.approach_course = None;
    let course = course_given(facts);
    if facts.has(Near) {
        (modes.lateral, modes.lateral_armed) = (course, None);
    } else {
        modes.lateral_armed = Some(course);
    }
}

/// The course and the path of the approach (pp. 315, 316, 322). Only the front course of a
/// localizer has a glide slope (p. 328).
fn approaches(modes: &mut Modes, facts: Facts) {
    modes.director = true;
    modes.approach_course = None;
    let (course, path) = if facts.has(GlidepathAhead) {
        (Gps, Glidepath)
    } else {
        (LOC, Glideslope)
    };
    modes.path_armed = Some(path);
    if modes.lateral == course {
        return;
    }
    let met = facts.has(Near) && course_given(facts) == course;
    if met && (facts.has(GpsSource) || facts.has(Heading)) {
        (modes.lateral, modes.lateral_armed) = (course, None);
    } else {
        modes.lateral_armed = Some(course);
    }
}

fn chooses(modes: &mut Modes, mode: Vertical) {
    modes.director = true;
    modes.choose(mode);
}

/// The keys of the table: one of each, however far a wheel is turned.
fn same_key(a: AfcsKey, b: AfcsKey) -> bool {
    core::mem::discriminant(&a) == core::mem::discriminant(&b)
}

/// What `key` makes of `modes`, with the page that says so; none where the table has no row.
pub(in super::super) fn pressed(
    key: AfcsKey,
    modes: Modes,
    facts: Facts,
) -> Option<(u16, Result<Modes, Refusal>)> {
    let mut rows = KEYS.iter().chain(descent::KEY);
    let row = rows.find(|row| same_key(row.key, key) && (row.when)(&modes, facts))?;
    let after = match row.does {
        Does::Refuses(why) => Err(why),
        Does::Changes(change) => {
            let mut after = modes;
            change(&mut after, facts);
            Ok(after.settled(facts))
        }
    };
    Some((row.page, after))
}
