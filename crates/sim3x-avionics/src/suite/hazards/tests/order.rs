//! Which of two alerts is told when one follows the other.

use alloc::vec::Vec;

use super::super::{HazardAlert, HazardKind};
use super::approach::{before, coming_down, flat};
use super::terrain::{alert, set_up};
use super::{all_heard, heard};
use crate::command::{AlertCommand, Command};
use crate::demo::{FIELD, FIELD_FT, Flier, STEP_S, steps_in};
use crate::earth::LatLon;
use crate::navdata::NavDb;
use crate::suite::alerts::{AlertLevel, Sound};
use crate::suite::fms::PlanCommand;
use crate::suite::settings::{LookAhead, Sensitivity, TerrainSetup};

/// Holds the aircraft `up_ft` above the flat land at a sink of `fpm` until after the next look.
fn hold(flier: &mut Flier, fpm: f64, up_ft: f64) {
    for _ in 0..steps_in(1.1) {
        flier.altitude_ft = FIELD_FT + up_ft;
        flier.vs_fpm = -fpm;
        flier.fly(STEP_S);
    }
}

fn far_from_any_airport() -> Flier {
    let mut flier = Flier::at(270.0, 25.0, 270.0);
    flier.world.relief = Some(flat);
    set_up(&mut flier, TerrainSetup::default());
    flier
}

/// The sink is stopped too late: its warning ends, and the ground is a few seconds away.
#[test]
fn the_ground_is_warned_of_though_the_warning_of_the_sink_was_silenced() {
    let mut flier = far_from_any_airport();
    hold(&mut flier, 3_000.0, 600.0);
    let sink = alert(&flier).unwrap();
    assert_eq!(
        (sink.kind, sink.level, sink.pressing),
        (HazardKind::DescentRate, AlertLevel::Warning, false)
    );
    flier.send(Command::Alert(AlertCommand::SilenceTerrain));
    hold(&mut flier, 1_000.0, 150.0);
    let ground = alert(&flier).unwrap();
    assert_eq!(
        (ground.kind, ground.level, ground.pressing),
        (HazardKind::Terrain, AlertLevel::Warning, true)
    );
    assert!(!flier.suite.hazards.terrain_silenced);
    assert_eq!(all_heard(&flier).last(), Some(&ground.sound()));
}

/// High ground three miles behind the beginning of the runway, passed over with too little to
/// spare.
fn hills_behind(at: LatLon) -> f64 {
    let is_hill = before(at) < -3.0;
    FIELD_FT + if is_hill { 1_250.0 } else { 0.0 }
}

/// Level for three seconds, which tells of the hills behind the runway, and then down to it so fast
/// that the sink is too great. Gives the alert of each second, and whether it is one kept.
fn levelled_and_pushed_down(
    [ground, descent_rate]: [Sensitivity; 2],
) -> Vec<(Option<HazardAlert>, bool)> {
    let look = LookAhead::Seconds120;
    let mut flier = coming_down(2.95, [4.78, 200.0], look, hills_behind);
    let setup = TerrainSetup {
        ground,
        descent_rate,
        look_ahead: look,
        ..TerrainSetup::default()
    };
    set_up(&mut flier, setup);
    let seconds = (0..8).map(|second| {
        for _ in 0..steps_in(1.0) {
            flier.vs_fpm = if second < 3 { 0.0 } else { -2_400.0 };
            flier.fly(STEP_S);
        }
        let kept = flier.suite.hazards.kept;
        (alert(&flier), kept.is_some_and(|(_, age_s)| age_s > 0.0))
    });
    seconds.collect()
}

#[test]
fn an_alert_whose_cause_is_gone_does_not_hide_a_sink_too_great() {
    let [on, off] = [Sensitivity::High, Sensitivity::Off];
    let [ground, sink, both] = [[on, off], [off, on], [on, on]].map(levelled_and_pushed_down);
    let caution = |alert: Option<HazardAlert>| {
        alert.is_some_and(|alert| alert.level == AlertLevel::Caution && !alert.pressing)
    };
    let mut met = 0;
    for ((ground, sink), both) in ground.iter().zip(&sink).zip(&both) {
        if ground.1 && caution(ground.0) && caution(sink.0) {
            met += 1;
            assert_eq!(both.0, sink.0);
        }
    }
    assert!(met > 0, "{ground:?} {sink:?}");
}

/// Whenever within the second between two looks the aircraft comes to five hundred feet.
#[test]
fn five_hundred_is_called_before_the_caution_of_a_sink() {
    for steps in 0..steps_in(1.0) {
        let mut flier = Flier::at(270.0, 4.5, 270.0);
        flier.world.relief = Some(flat);
        let field = NavDb::named(&flier.world, "KTST", FIELD).remove(0);
        let there = alloc::boxed::Box::new(field);
        flier.send(Command::Plan(PlanCommand::DirectTo(there, None)));
        let sink_alone = TerrainSetup {
            ground: Sensitivity::Off,
            ..TerrainSetup::default()
        };
        set_up(&mut flier, sink_alone);
        flier.altitude_ft = FIELD_FT + 1_500.0;
        flier.fly(1.0 + f64::from(steps) * STEP_S);
        hold(&mut flier, 1_700.0, 495.0);
        let calls = [Sound::FiveHundred, Sound::CautionSinkRate];
        assert_eq!(calls.map(|sound| heard(&flier, sound)), [1, 1], "{steps}");
        let told = all_heard(&flier);
        let place = |sound| told.iter().position(|heard| *heard == sound);
        assert!(place(calls[0]) < place(calls[1]), "{steps} {told:?}");
    }
}

/// A ridge under the way down to the runway, a mile and a half before it.
fn ridge_under_the_way(at: LatLon) -> f64 {
    let is_ridge = (1.5..1.7).contains(&before(at));
    FIELD_FT + if is_ridge { 430.0 } else { 0.0 }
}

/// What an alert is about, its level, and whether it is the more pressing.
type Told = (HazardKind, AlertLevel, bool);

/// Two alerts that gusts bring by turns, each with the sink and the height above the land it is
/// given at.
struct Pair {
    flier: fn() -> Flier,
    told: [Told; 2],
    /// Whether each is worse than the other in one way or another, and so is told of after it.
    worse: [bool; 2],
    given_at: [[f64; 2]; 2],
}

/// Over the ridge, on a steep way down to the runway.
fn over_the_ridge() -> Flier {
    let look = LookAhead::Seconds60;
    coming_down(2.5, [4.5, 200.0], look, ridge_under_the_way)
}

/// Of the first two pairs the one is ahead in the order of the alerts, and the other the graver.
/// The third is of one kind and has one voice for both.
const PAIRS: [Pair; 3] = [
    Pair {
        flier: over_the_ridge,
        told: [
            (HazardKind::Terrain, AlertLevel::Caution, false),
            (HazardKind::DescentRate, AlertLevel::Caution, true),
        ],
        worse: [true, true],
        given_at: [[2_200.0, 1_160.0], [2_300.0, 1_210.0]],
    },
    Pair {
        flier: far_from_any_airport,
        told: [
            (HazardKind::DescentRate, AlertLevel::Warning, false),
            (HazardKind::Terrain, AlertLevel::Warning, true),
        ],
        worse: [true, true],
        given_at: [[1_600.0, 350.0], [1_550.0, 350.0]],
    },
    Pair {
        flier: over_the_ridge,
        told: [
            (HazardKind::DescentRate, AlertLevel::Caution, false),
            (HazardKind::DescentRate, AlertLevel::Caution, true),
        ],
        worse: [false, true],
        given_at: [[2_250.0, 1_230.0], [2_300.0, 1_230.0]],
    },
];

/// Holds the aircraft where it is, with a sink and a height above the land, until the next look.
/// Gives what that finds and the voices it brings: a warning that is to be said again and again,
/// or else what was given to be said once.
fn look(flier: &mut Flier, [fpm, up_ft]: [f64; 2]) -> (Option<Told>, Vec<Sound>) {
    let (at, kt, before) = (flier.at, flier.tas_kt, all_heard(flier).len());
    let mut looked = false;
    while !looked {
        (flier.altitude_ft, flier.vs_fpm) = (FIELD_FT + up_ft, -fpm);
        flier.fly(STEP_S);
        (flier.at, flier.tas_kt) = (at, kt);
        looked = flier.suite.hazards.since_terrain_s == 0.0;
    }
    let told = alert(flier).map(|alert| (alert.kind, alert.level, alert.pressing));
    let once = all_heard(flier).split_off(before);
    let warning = flier.suite.hazards.pull_up();
    (told, warning.map_or(once, |sound| [sound].to_vec()))
}

impl Pair {
    /// Brings the one of the pair, and gives how many voices that is told with.
    fn bring(&self, flier: &mut Flier, one: usize) -> usize {
        let (told, voices) = look(flier, self.given_at[one]);
        assert_eq!(told, Some(self.told[one]));
        voices.len()
    }
}

/// Each is told as it first comes, if it is worse than the one before. After that neither is news
/// against the other. Of two warnings one or the other is always being said.
#[test]
fn two_alerts_that_take_turns_are_not_told_at_every_look() {
    for pair in &PAIRS {
        for first in [0, 1] {
            let mut flier = (pair.flier)();
            let voices = (0..10).map(|n| pair.bring(&mut flier, (first + n) % 2));
            let voices: Vec<usize> = voices.collect();
            if pair.told.iter().all(|told| told.1 == AlertLevel::Warning) {
                assert_eq!(voices, [1; 10], "{:?}", pair.told);
                continue;
            }
            let second = pair.worse[1 - first];
            assert_eq!(voices[..2], [1, usize::from(second)], "{:?}", pair.told);
            // Seven seconds after the last voice comes the next.
            let later = &voices[1 + usize::from(second)..];
            assert_eq!(
                later[..7],
                [0, 0, 0, 0, 0, 0, 1],
                "{:?} from {first}",
                pair.told
            );
        }
    }
}

#[test]
fn two_alerts_that_take_turns_stay_silenced() {
    for pair in &PAIRS {
        for last in [0, 1] {
            let mut flier = (pair.flier)();
            pair.bring(&mut flier, 1 - last);
            pair.bring(&mut flier, last);
            flier.send(Command::Alert(AlertCommand::SilenceTerrain));
            for n in 1..=10 {
                let voices = pair.bring(&mut flier, (last + n) % 2);
                assert_eq!(voices, 0, "{:?} look {n}", pair.told);
                assert!(flier.suite.hazards.terrain_silenced, "look {n}");
            }
        }
    }
}

/// The caution of the ground, its warning and the pressing one, with the cautions by turns before
/// them, heard and silenced.
#[test]
fn what_grows_worse_after_two_took_turns_is_told_at_once() {
    let pair = &PAIRS[0];
    for silenced in [false, true] {
        let mut flier = (pair.flier)();
        let turns = [0, 1, 0, 1, 0].map(|one| pair.bring(&mut flier, one));
        assert_eq!(turns, [1, 1, 0, 0, 0]);
        if silenced {
            flier.send(Command::Alert(AlertCommand::SilenceTerrain));
        }
        let worse = [
            ([2_250.0, 1_140.0], false, Sound::TerrainPullUp),
            ([2_100.0, 930.0], true, Sound::TerrainTwicePullUp),
        ];
        for (given_at, pressing, voice) in worse {
            let told = (HazardKind::Terrain, AlertLevel::Warning, pressing);
            let found = look(&mut flier, given_at);
            assert_eq!(found, (Some(told), [voice].to_vec()), "{silenced}");
            assert!(!flier.suite.hazards.terrain_silenced);
        }
    }
}

#[test]
fn the_last_seconds_of_a_sink_are_told_with_pull_up_alone() {
    let mut flier = far_from_any_airport();
    for (fpm, pressing, voice) in [
        (1_600.0, false, Sound::SinkRatePullUp),
        (2_400.0, true, Sound::PullUp),
    ] {
        let told = (HazardKind::DescentRate, AlertLevel::Warning, pressing);
        let found = look(&mut flier, [fpm, 350.0]);
        assert_eq!(found, (Some(told), [voice].to_vec()), "{fpm}");
    }
}

/// After twenty seconds of a caution the warning is another event, whether the crew has silenced
/// the first or not.
#[test]
fn a_warning_that_comes_back_after_a_longer_caution_is_told_at_once() {
    for silenced in [false, true] {
        for seconds in 20..27 {
            let mut flier = far_from_any_airport();
            let sinks = [1_600.0, 350.0];
            let warning = look(&mut flier, sinks);
            assert_eq!(warning.1, [Sound::SinkRatePullUp]);
            if silenced {
                flier.send(Command::Alert(AlertCommand::SilenceTerrain));
            }
            for _ in 0..seconds {
                let (told, _) = look(&mut flier, [1_000.0, 600.0]);
                assert_eq!(told, Some((HazardKind::Terrain, AlertLevel::Caution, true)));
            }
            assert_eq!(look(&mut flier, sinks), warning, "{silenced} {seconds}");
        }
    }
}

/// Over the flat land: a caution of it, and a warning of it a few seconds away.
const CAUTION_AND_WARNING: [[f64; 2]; 2] = [[600.0, 700.0], [1_550.0, 350.0]];

/// How many voices each of the looks brings, that find the caution (0) or the warning (1).
fn voices(flier: &mut Flier, looks: &[usize]) -> Vec<usize> {
    let mut given = |one: &usize| {
        let (told, voices) = look(flier, CAUTION_AND_WARNING[*one]);
        let wanted = [
            (HazardKind::Terrain, AlertLevel::Caution, false),
            (HazardKind::Terrain, AlertLevel::Warning, true),
        ];
        assert_eq!(told, Some(wanted[*one]));
        voices.len()
    };
    looks.iter().map(&mut given).collect()
}

/// Of the two the crew saw the caution as it silenced it.
#[test]
fn a_warning_that_comes_back_after_its_caution_was_silenced_is_told() {
    let mut flier = far_from_any_airport();
    assert_eq!(voices(&mut flier, &[1, 0]), [1, 0]);
    flier.send(Command::Alert(AlertCommand::SilenceTerrain));
    assert_eq!(voices(&mut flier, &[0, 1]), [0, 1]);
    assert!(!flier.suite.hazards.terrain_silenced);
}

/// It is said for as long as it stands, and at once when it comes back; its caution waits for
/// seven seconds from the last of it.
#[test]
fn a_warning_is_said_at_every_look_and_a_caution_after_it_in_its_time() {
    let mut flier = far_from_any_airport();
    let given = voices(&mut flier, &[1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1]);
    assert_eq!(given, [1, 1, 1, 0, 0, 0, 0, 0, 0, 1, 0, 1, 1]);
}

/// Seven seconds after the last voice, not at the look after them.
#[test]
fn a_steady_alert_is_repeated_every_seven_seconds() {
    let mut flier = far_from_any_airport();
    let given = voices(&mut flier, &[0; 15]);
    assert_eq!(given, [1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1]);
}

/// The caution between has nothing to add; what the crew has silenced as it was warned stays
/// silent.
#[test]
fn of_a_caution_and_its_warning_that_take_turns_the_warning_is_said_each_time() {
    let mut flier = far_from_any_airport();
    let turns = [1, 0].repeat(10);
    assert_eq!(voices(&mut flier, &turns), turns);

    assert_eq!(voices(&mut flier, &[1]), [1]);
    flier.send(Command::Alert(AlertCommand::SilenceTerrain));
    assert_eq!(voices(&mut flier, &[0, 1].repeat(10)), [0; 20]);
    assert!(flier.suite.hazards.terrain_silenced);
}

/// The alert of the land where the looks are `true`, and none high above it where they are not.
/// Gives how many voices each brings.
fn coming_and_going(flier: &mut Flier, given_at: [f64; 2], looks: &[bool]) -> Vec<usize> {
    let high_above = [0.0, 2_500.0];
    let mut given = |is_near: &bool| {
        let (told, voices) = look(flier, if *is_near { given_at } else { high_above });
        assert_eq!(told.is_some(), *is_near);
        voices.len()
    };
    looks.iter().map(&mut given).collect()
}

/// It is told again as if it had stood: never less than seven seconds after the last voice.
#[test]
fn a_caution_that_comes_and_goes_is_not_told_at_every_return() {
    let [caution, _] = CAUTION_AND_WARNING;
    let mut flier = far_from_any_airport();
    let given = coming_and_going(&mut flier, caution, &[true, false].repeat(9));
    let wanted = [1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    assert_eq!(given, wanted);

    let mut flier = far_from_any_airport();
    let back = [true, false, true, true, true, true, true, true];
    let given = coming_and_going(&mut flier, caution, &back);
    assert_eq!(given, [1, 0, 0, 0, 0, 0, 0, 1]);
}

#[test]
fn a_caution_that_comes_back_after_a_while_is_told_at_once() {
    let [caution, _] = CAUTION_AND_WARNING;
    let mut flier = far_from_any_airport();
    let mut looks = [false; 10];
    (looks[0], looks[9]) = (true, true);
    let given = coming_and_going(&mut flier, caution, &looks);
    assert_eq!(given, [1, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
}

/// The crew's silence ends with the alert it was for. A caution then still waits for its time, a
/// warning never does.
#[test]
fn a_warning_that_comes_back_never_waits() {
    let [caution, warning] = CAUTION_AND_WARNING;
    // The silenced look is already one second after the last audible caution.
    let back = [false, true, true, true, true, true, true];
    for (given_at, wanted) in [
        (caution, [0, 0, 0, 0, 0, 1, 0]),
        (warning, [0, 1, 1, 1, 1, 1, 1]),
    ] {
        let mut flier = far_from_any_airport();
        assert_eq!(coming_and_going(&mut flier, given_at, &[true]), [1]);
        flier.send(Command::Alert(AlertCommand::SilenceTerrain));
        assert_eq!(coming_and_going(&mut flier, given_at, &[true]), [0]);
        let given = coming_and_going(&mut flier, given_at, &back);
        assert_eq!(given, wanted, "{given_at:?}");
    }

    let mut flier = far_from_any_airport();
    let turns = [true, false].repeat(9);
    assert_eq!(
        coming_and_going(&mut flier, warning, &turns),
        [1, 0].repeat(9)
    );
}

/// Only the voice may wait: the plate stands from the look that finds the alert.
#[test]
fn the_plate_stands_while_the_voice_waits() {
    let mut flier = far_from_any_airport();
    let caution = CAUTION_AND_WARNING[0];
    let given = coming_and_going(&mut flier, caution, &[true, false]);
    assert_eq!(given, [1, 0]);
    let (told, voices) = look(&mut flier, caution);
    assert!(voices.is_empty());
    let expected = (HazardKind::Terrain, AlertLevel::Caution, false);
    assert_eq!(told, Some(expected));
    assert!(!flier.suite.hazards.terrain_silenced);
}
