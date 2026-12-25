//! What a step makes of the modes: what has lost its source gives way, and what is met is
//! captured.

use super::super::super::super::{ArmedDescent, Lateral, Vertical};
use super::super::facts::Fact::{self, *};
use super::super::facts::Facts;
use super::{Alert, LOC, Modes, barred, course_given, course_of};
use Lateral::{BackCourse, GoAround, Gps, Heading as Hdg, Level, Roll, Takeoff, Track as Trk, Vor};
use Vertical::{Glidepath, Glideslope, Pitch, Profile};

/// What an active lateral mode needs (pp. 303, 321 to 323); any of the sets will do.
fn lateral_needs(mode: Lateral) -> &'static [&'static [Fact]] {
    match mode {
        Hdg => &[&[Heading]],
        Trk => &[&[Track]],
        Gps => &[&[Guided, GpsSource], &[Guided, Switched]],
        Vor => &[&[Range, RangeHeard, Position]],
        Lateral::Localizer | BackCourse => &[&[Localizer, Position]],
        Roll | Level | Takeoff | GoAround => &[&[]],
    }
}

/// What a lateral mode needs to be armed. A station may be out of reach (p. 323), and a
/// localizer may still be ahead (p. 322).
fn armed_lateral_needs(mode: Lateral) -> &'static [&'static [Fact]] {
    match mode {
        Gps => &[&[Guided, GpsSource]],
        Vor => &[&[Range]],
        Lateral::Localizer => &[&[Localizer, Position], &[LocalizerAhead, Position]],
        BackCourse => &[&[Localizer, Position]],
        _ => &[],
    }
}

/// What a vertical mode needs (pp. 303, 313, 315, 316).
fn vertical_needs(mode: Vertical) -> &'static [&'static [Fact]] {
    match mode {
        Pitch | Vertical::Takeoff | Vertical::GoAround => &[&[]],
        Glidepath => &[&[Air, Path]],
        Glideslope => &[&[Air, Slope, Position]],
        Profile => &[&[Air, Descent]],
        _ => &[&[Air]],
    }
}

fn armed_vertical_needs(mode: Vertical) -> &'static [&'static [Fact]] {
    match mode {
        Glidepath => &[&[Air, GlidepathAhead]],
        Glideslope => &[
            &[Air, Localizer, Position],
            &[Air, LocalizerAhead, Position],
        ],
        Profile => &[&[Air, DescentAhead]],
        _ => &[],
    }
}

/// A lateral mode can stay as it is. What a receiver gives is not flown without a navigation
/// database (p. 325).
fn lateral_stays(mode: Lateral, facts: Facts) -> bool {
    let receives = matches!(mode, Vor | Lateral::Localizer | BackCourse);
    !(receives && facts.has(NoNavdata)) && given(facts, lateral_needs(mode))
}

/// The same of an armed one. A station is waited for whatever is missing.
fn armed_lateral_stays(mode: Lateral, facts: Facts) -> bool {
    let receives = matches!(mode, Lateral::Localizer | BackCourse);
    !(receives && facts.has(NoNavdata)) && given(facts, armed_lateral_needs(mode))
}

/// A vertical mode can stay as it is, by what is there and by what bars it. A descent ends
/// too where the selected altitude is not below the aircraft (supplement, section 4).
fn vertical_stays(mode: Vertical, facts: Facts) -> bool {
    let barred = mode == Profile && (barred(facts).is_some() || !facts.has(Room));
    !barred && given(facts, vertical_needs(mode))
}

/// The same of an armed one. A descent waits for a lower selected altitude.
fn armed_vertical_stays(mode: Vertical, facts: Facts) -> bool {
    let barred = mode == Profile && barred(facts).is_some();
    !barred && given(facts, armed_vertical_needs(mode))
}

fn given(facts: Facts, needs: &[&[Fact]]) -> bool {
    needs
        .iter()
        .any(|set| set.iter().all(|fact| facts.has(*fact)))
}

/// An armed mode of `modes` that has no source in the world, or not its course.
pub(in super::super) fn sourceless(modes: Modes, facts: Facts) -> bool {
    let lateral = modes.lateral_armed;
    let descent = modes.descent_armed.map(|_| Profile);
    let paths = [modes.path_armed, descent];
    lateral.is_some_and(|mode| !armed_lateral_stays(mode, facts))
        || paths.into_iter().flatten().any(|path| {
            !armed_vertical_stays(path, facts)
                || course_of(path, facts).is_some_and(|course| !modes.on(course))
        })
}

/// What a step in a world makes of `modes`. Where an altitude is being captured this
/// depends on how near it is: those rows are flown, one by one, in the tables beside this.
pub(in super::super) fn stepped(modes: Modes, facts: Facts) -> Modes {
    let mut after = modes;
    let fails = |modes: &mut Modes, alert| {
        if modes.engaged {
            (modes.engaged, modes.alert) = (false, alert);
        }
    };
    if !facts.has(Attitude) {
        fails(&mut after, Alert::Failure);
        after.turn_off();
        return after.settled(facts);
    }
    if !facts.has(Servos) || !facts.has(Air) {
        fails(&mut after, Alert::Failure);
    }
    if facts.has(Held) || facts.has(Trims) {
        fails(&mut after, Alert::ByHand);
    }
    if after.director {
        after = loses(after, facts);
        after = captures(after, facts);
    }
    after.settled(facts)
}

/// Every mode whose source is gone gives way (pp. 303, 313, 314, 322, 323).
fn loses(mut modes: Modes, facts: Facts) -> Modes {
    let keeps = |mode: &Lateral| armed_lateral_stays(*mode, facts);
    // The source that has changed itself brings its localizer (p. 322).
    let now = facts.has(SwitchedItself) && !modes.switch_answered;
    modes.switch_answered = facts.has(SwitchedItself);
    let flown = modes.lateral == Gps && modes.lateral_armed.is_none();
    if now && (flown || modes.lateral_armed == Some(Gps)) {
        modes.lateral_armed = Some(LOC);
    }
    modes.lateral_armed = modes.lateral_armed.filter(keeps);
    if !lateral_stays(modes.lateral, facts) {
        if modes.lateral == Vor && facts.has(Range) {
            modes.lateral_armed = Some(Vor);
        }
        modes.lateral = Roll;
    }
    let keeps = |mode: Vertical| armed_vertical_stays(mode, facts);
    modes.path_armed = modes.path_armed.filter(|path| keeps(*path));
    modes.descent_armed = modes.descent_armed.filter(|_| keeps(Profile));
    if !vertical_stays(modes.vertical, facts) {
        // The descent may be met again, but not where it was given up (p. 314).
        if modes.vertical == Profile && keeps(Profile) {
            modes.descent_armed = Some(ArmedDescent::Crossing);
        }
        modes.vertical = Pitch;
    }
    modes.settled(facts)
}

/// Every armed mode whose course or path is reached becomes active.
fn captures(mut modes: Modes, facts: Facts) -> Modes {
    if let Some(armed) = modes.lateral_armed {
        let localizer = matches!(armed, Lateral::Localizer | BackCourse) && facts.has(Localizer);
        // Which way a localizer is flown shows in the heading (p. 328), but with a glide
        // slope it is the front course that is meant.
        let slope = modes.path_armed == Some(Glideslope);
        let course = if localizer && slope {
            LOC
        } else {
            course_given(facts)
        };
        if localizer && facts.has(Heading) {
            modes.lateral_armed = (modes.lateral != course).then_some(course);
        }
        let there = match armed {
            Lateral::Localizer | BackCourse => {
                localizer && facts.has(Heading) && !(slope && facts.has(Back))
            }
            Gps => facts.has(GpsSource),
            _ => facts.has(RangeHeard),
        };
        let located = facts.has(GpsSource) || (facts.has(Position) && !facts.has(NoNavdata));
        if there && located && facts.has(Near) {
            (modes.lateral, modes.lateral_armed) = (course, None);
        }
        modes = modes.settled(facts);
    }
    if !facts.has(Air) {
        return modes;
    }
    let along = |path| course_of(path, facts).is_none_or(|course| modes.lateral == course);
    let on_path = |path: &Vertical| along(*path) && facts.has(PathMet);
    if let Some(path) = modes.path_armed.filter(on_path) {
        (modes.vertical, modes.path_armed, modes.descent_armed) = (path, None, None);
        return modes;
    }
    let met = match modes.descent_armed {
        Some(ArmedDescent::InScale) => facts.has(DescentInScale),
        Some(ArmedDescent::Crossing) => facts.has(DescentInScale) && facts.has(DescentMet),
        Some(ArmedDescent::Interrupted) => {
            if along(Profile) && facts.has(DescentInScale) && !facts.has(DescentMet) {
                modes.descent_armed = Some(ArmedDescent::Crossing);
            }
            false
        }
        None => false,
    };
    if met && along(Profile) && facts.has(Room) {
        (modes.vertical, modes.descent_armed) = (Profile, None);
    }
    modes
}
