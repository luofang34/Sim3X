//! Every combination of modes that can be reached, crossed with every key and every change
//! of what is received or works: each does what the transition table says, and keeps the
//! rules that hold for all of them.

use alloc::borrow::ToOwned;
use alloc::collections::btree_map::Entry;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use std::io::Write as _;

use super::super::{Afcs, AfcsKey, Disconnect, Lateral, Vertical};
use super::bits::{Sums, of_autopilot, refusal};
use crate::demo::STEP_S;
use crate::refusal::Refusal;
use crate::suite::Suite;
use expected::{Modes, pressed, sourceless, stepped};
use worlds::World;

mod expected;
mod facts;
mod worlds;

const KEYS: [AfcsKey; 19] = [
    AfcsKey::Autopilot,
    AfcsKey::Director,
    AfcsKey::Level,
    AfcsKey::Heading,
    AfcsKey::Track,
    AfcsKey::Nav,
    AfcsKey::Approach,
    AfcsKey::Altitude,
    AfcsKey::VerticalSpeed,
    AfcsKey::Airspeed,
    AfcsKey::VerticalNav,
    AfcsKey::Wheel(3),
    AfcsKey::Wheel(-3),
    AfcsKey::Bank(2),
    AfcsKey::YawDamper,
    AfcsKey::TakeoffGoAround,
    AfcsKey::Disconnect,
    AfcsKey::Acknowledge,
    AfcsKey::Protection,
];

/// What the search comes to, bit for bit, in an aircraft with everything and in one without
/// what can be left out. A change that is to change nothing leaves both as they are.
const SUMS_OF_THE_WHOLE: Sums = Sums {
    flown: 0xdd66_0822_b502_d1c1,
    timers: 0x2486_7cdb_2906_60da,
};
const SUMS_OF_THE_BARE: Sums = Sums {
    flown: 0xa348_eb0a_646c_96e6,
    timers: 0xf6ee_2652_8e8f_dff9,
};

/// What tells two states apart; times and references do not. The search meets most states
/// thousands of times, so this is no text.
type Key = [u8; 12];

fn key_of(afcs: &Afcs) -> Key {
    let lateral = |mode: Option<Lateral>| mode.map_or(0, |mode| mode as u8 + 1);
    let vertical = |mode: Option<Vertical>| mode.map_or(0, |mode| mode as u8 + 1);
    let alert = match afcs.disconnect {
        None => 0,
        Some(Disconnect::Manual(_)) => 1,
        Some(Disconnect::Automatic) => 2,
    };
    [
        afcs.director.into(),
        afcs.engaged.into(),
        lateral(afcs.lateral_armed),
        lateral(Some(afcs.lateral)),
        vertical(Some(afcs.vertical)),
        vertical(afcs.altitude_armed),
        vertical(afcs.path_armed),
        afcs.descent_armed.map_or(0, |armed| armed as u8 + 1),
        alert,
        afcs.began_at_ft.is_some().into(),
        afcs.switch_answered.into(),
        lateral(afcs.approach_course),
    ]
}

/// The rules every state keeps.
fn broken_rule(afcs: &Afcs) -> Option<&'static str> {
    let armed_altitude = match afcs.vertical {
        _ if !afcs.director => afcs.altitude_armed.is_none(),
        mode if mode.captures() => afcs.altitude_armed == Some(Vertical::Altitude),
        // Without air data there is no altitude to look for.
        mode if mode.seeks_altitude() => afcs.altitude_armed.is_none_or(Vertical::captures),
        _ => afcs.altitude_armed.is_none(),
    };
    let on = |lateral| afcs.lateral == lateral || afcs.lateral_armed == Some(lateral);
    let nothing_armed = afcs.lateral_armed.is_none() && afcs.vertical_armed().next().is_none();
    let rules = [
        (
            afcs.director || !afcs.engaged,
            "the autopilot follows a director",
        ),
        (
            afcs.director || nothing_armed,
            "nothing is armed without a director",
        ),
        (
            armed_altitude,
            "the armed altitude belongs to the vertical mode",
        ),
        (
            afcs.lateral_armed != Some(afcs.lateral),
            "a mode is not both active and armed",
        ),
        (
            afcs.lateral_armed.is_none_or(Lateral::navigates),
            "only a course is armed",
        ),
        (
            afcs.vertical_armed().all(|armed| armed != afcs.vertical),
            "a path is not both active and armed",
        ),
        (
            afcs.path_armed != Some(Vertical::Glideslope) || on(Lateral::Localizer),
            "a glide slope is armed with its localizer",
        ),
        (
            afcs.path_armed != Some(Vertical::Glidepath) || on(Lateral::Gps),
            "a glidepath is armed with its course",
        ),
        (
            !afcs.director
                || afcs.vertical != Vertical::Glideslope
                || afcs.lateral == Lateral::Localizer,
            "a glide slope is flown on its localizer",
        ),
        (
            !afcs.director || afcs.vertical != Vertical::Glidepath || afcs.lateral == Lateral::Gps,
            "a glidepath is flown on its course",
        ),
    ];
    rules.iter().find(|(kept, _)| !kept).map(|(_, rule)| *rule)
}

/// The rules of a state the laws have just worked with.
fn broken_rule_of_step(afcs: &Afcs, suite: &Suite) -> Option<&'static str> {
    let sensed = &suite.sensed;
    let good = sensed.servos.available && sensed.attitude.is_some() && sensed.air.is_some();
    let limits = &suite.aircraft.autopilot;
    let [low, high] = limits.pitch_deg;
    let commanded = afcs.commands.is_none_or(|asked| {
        asked.roll_deg.abs() <= limits.bank_deg && (low..=high).contains(&asked.pitch_deg)
    });
    let rules = [
        (!afcs.engaged || good, "the autopilot flies on good data"),
        (
            !afcs.engaged || !sensed.servos.disconnect_held,
            "the button takes the autopilot off",
        ),
        (
            afcs.director == afcs.commands.is_some(),
            "the director commands while it is on",
        ),
        (commanded, "commands stay within their limits"),
        (
            !afcs.director || sensed.attitude.is_some(),
            "a director has an attitude",
        ),
    ];
    rules.iter().find(|(kept, _)| !kept).map(|(_, rule)| *rule)
}

/// The states found so far, with the way to each.
#[derive(Default)]
struct Search {
    found: BTreeMap<Key, (Afcs, String)>,
    open: VecDeque<Key>,
    wrong: Vec<String>,
    /// Over what every step and every key came to, in the order of the search.
    sums: Sums,
}

impl Search {
    fn add(&mut self, afcs: &Afcs, way: impl Fn() -> String, wrong: Option<String>) {
        if let Some(why) = wrong {
            self.wrong
                .push(format!("{why}: {} -> {:?}", way(), Modes::of(afcs)));
        }
        let key = key_of(afcs);
        if let Entry::Vacant(place) = self.found.entry(key) {
            place.insert((afcs.clone(), way()));
            self.open.push_back(key);
        }
    }
}

impl Search {
    /// Adds what the autopilot has come to.
    fn sum_up(&mut self, afcs: &Afcs) {
        of_autopilot(afcs, &mut |name, bits| self.sums.add(name, bits));
    }

    fn reached(&self, wanted: &dyn Fn(&Afcs) -> bool) -> bool {
        self.found.values().any(|(afcs, _)| wanted(afcs))
    }
}

/// An altitude is captured, held, or given up for another that was selected meanwhile. Which
/// of these a step does depends on how near it is, which no table of modes tells.
fn at_an_altitude(expected: Modes, now: Modes) -> bool {
    let capture = expected.altitude_armed.filter(|mode| mode.captures());
    let ends_descent = capture == Some(Vertical::ProfileCapture);
    let captured = capture.is_some_and(|mode| {
        let descent_armed = expected.descent_armed.filter(|_| !ends_descent);
        let there = Modes {
            vertical: mode,
            altitude_armed: Some(Vertical::Altitude),
            descent_armed,
            ..expected
        };
        now == there
    });
    let held = Modes {
        vertical: Vertical::Altitude,
        altitude_armed: None,
        ..expected
    };
    let given_up = Modes {
        vertical: Vertical::Pitch,
        altitude_armed: now.altitude_armed.filter(|mode| mode.captures()),
        ..expected
    };
    let selected = expected.vertical == Vertical::SelectedCapture;
    captured || (expected.vertical.captures() && now == held) || (selected && now == given_up)
}

/// What is wrong with a step from `before` in `world` that led to `after`.
fn wrong_step(before: &Afcs, after: &Afcs, world: &World) -> Option<String> {
    let broken = broken_rule(after).or_else(|| broken_rule_of_step(after, &world.suite));
    if let Some(rule) = broken {
        return Some(rule.to_owned());
    }
    let (expected, now) = (stepped(Modes::of(before), world.facts), Modes::of(after));
    if sourceless(now, world.facts) {
        return Some("a mode is armed without its source".to_owned());
    }
    let fits = expected == now || at_an_altitude(expected, now);
    (!fits).then(|| format!("a step in {} gives not {expected:?}", world.name))
}

/// `key` selects a mode whose loss still flashes: it ends the flashing, whatever else it can
/// do (p. 303).
fn answers_a_loss(key: AfcsKey, afcs: &Afcs) -> bool {
    let lateral = afcs.flashing.lost_lateral.map(|(mode, _)| mode);
    let vertical = afcs.flashing.lost_vertical.map(|(mode, _)| mode);
    match key {
        AfcsKey::Heading => lateral == Some(Lateral::Heading),
        AfcsKey::Track => lateral == Some(Lateral::Track),
        AfcsKey::Nav => lateral.is_some_and(Lateral::navigates),
        AfcsKey::Altitude => vertical == Some(Vertical::Altitude),
        AfcsKey::VerticalSpeed => vertical == Some(Vertical::VerticalSpeed),
        AfcsKey::Airspeed => vertical == Some(Vertical::Airspeed),
        AfcsKey::VerticalNav => vertical == Some(Vertical::Profile),
        AfcsKey::Approach => vertical.is_some_and(Vertical::is_approach_path),
        AfcsKey::Level => vertical == Some(Vertical::Level),
        _ => false,
    }
}

/// What is wrong with `key` pressed in `world`, which led from `before` to `after`.
fn wrong_key(
    key: AfcsKey,
    before: &Afcs,
    after: Result<&Afcs, Refusal>,
    world: &World,
) -> Option<String> {
    let Some((page, expected)) = pressed(key, Modes::of(before), world.facts) else {
        return Some("the table has no row".to_owned());
    };
    let answers = answers_a_loss(key, before);
    let expected = match expected {
        Err(_) if answers => Ok(Modes::of(before)),
        expected => expected,
    };
    let now = match after {
        Ok(after) if answers && answers_a_loss(key, after) => {
            return Some("the lost mode still flashes".to_owned());
        }
        Ok(after) => {
            if let Some(rule) = broken_rule(after) {
                return Some(rule.to_owned());
            }
            if sourceless(Modes::of(after), world.facts) {
                return Some("a mode is armed without its source".to_owned());
            }
            Ok(Modes::of(after))
        }
        Err(why) if why.message().is_none() => {
            return Some(format!("{why:?} tells the crew nothing"));
        }
        Err(why) => Err(why),
    };
    (now != expected).then(|| format!("in {}, p. {page} gives {expected:?}", world.name))
}

/// From every state, one step in every world and every key there. `look` is told of each step
/// with its keys: the way to it, and the sum so far.
fn explore(worlds: &[World], look: &mut dyn FnMut(&dyn Fn() -> String, Sums)) -> Search {
    let mut search = Search::default();
    search.add(&Afcs::default(), String::new, None);
    while let Some(key) = search.open.pop_front() {
        let (afcs, way) = search.found[&key].clone();
        for world in worlds {
            let situation = world.suite.situation();
            let selected = world.suite.selections.selected_heading();
            let mut after = afcs.clone();
            let turn_left_deg = after.step(&situation, selected, STEP_S);
            let way = || format!("{way} @{}", world.name);
            search.add(&after, way, wrong_step(&afcs, &after, world));
            search.sum_up(&after);
            let turn_deg = turn_left_deg.unwrap_or(selected.turn_deg);
            search.sums.add("bug_turn_deg", turn_deg.to_bits());
            for key in KEYS {
                let mut copy = after.clone();
                let done = copy.press(key, &situation).map_err(Refusal::from);
                let wrong = wrong_key(key, &after, done.map(|()| &copy), world);
                let way = || format!("{} {key:?}", way());
                if let Err(why) = done {
                    let told = wrong.map(|wrong| format!("{wrong}: {}", way()));
                    search.wrong.extend(told);
                    search.sums.add("refused", refusal(why));
                } else {
                    search.add(&copy, way, wrong);
                    search.sum_up(&copy);
                }
            }
            look(&way, search.sums);
        }
        if search.wrong.len() > 5 {
            break;
        }
    }
    let first: Vec<_> = search.wrong.iter().take(8).collect();
    assert!(search.wrong.is_empty(), "{first:#?}");
    search
}

#[test]
fn every_state_and_every_key_do_what_the_table_says() {
    let worlds = worlds::all(worlds::WHOLE);
    let search = explore(&worlds, &mut |_, _| {});
    assert_eq!(search.sums, SUMS_OF_THE_WHOLE, "bit for bit");
    let reached = |wanted: &dyn Fn(&Afcs) -> bool| search.reached(wanted);
    for mode in [
        Lateral::Roll,
        Lateral::Heading,
        Lateral::Track,
        Lateral::Gps,
        Lateral::Vor,
        Lateral::Localizer,
        Lateral::BackCourse,
        Lateral::Level,
        Lateral::Takeoff,
        Lateral::GoAround,
    ] {
        assert!(
            reached(&|afcs| afcs.lateral == mode),
            "{mode:?} was never reached"
        );
        let armed = reached(&|afcs| afcs.lateral_armed == Some(mode));
        assert_eq!(armed, mode.navigates(), "{mode:?} armed");
    }
    for mode in [
        Vertical::Pitch,
        Vertical::SelectedCapture,
        Vertical::ProfileCapture,
        Vertical::Altitude,
        Vertical::VerticalSpeed,
        Vertical::Airspeed,
        Vertical::Profile,
        Vertical::Glidepath,
        Vertical::Glideslope,
        Vertical::Level,
        Vertical::Takeoff,
        Vertical::GoAround,
    ] {
        assert!(
            reached(&|afcs| afcs.vertical == mode),
            "{mode:?} was never reached"
        );
    }
    for path in [Vertical::Glidepath, Vertical::Glideslope] {
        let both = |afcs: &Afcs| afcs.path_armed == Some(path) && afcs.descent_armed.is_some();
        assert!(reached(&both), "a descent and {path:?} armed together");
        let led = |afcs: &Afcs| afcs.path_armed == Some(path) && afcs.vertical == Vertical::Profile;
        assert!(reached(&led), "{path:?} armed on the descent");
    }
    can_be_left(&search, &worlds[0].suite);
}

/// An installation without the level key, the track and the takeoff mode, that is flown by
/// hand in a go-around, goes by the same table.
#[test]
fn what_is_not_installed_is_never_reached() {
    let worlds = worlds::all(worlds::BARE);
    let search = explore(&worlds, &mut |_, _| {});
    assert_eq!(search.sums, SUMS_OF_THE_BARE, "bit for bit");
    for mode in [Lateral::Level, Lateral::Track, Lateral::Takeoff] {
        assert!(!search.reached(&|afcs| afcs.lateral == mode), "{mode:?}");
    }
    assert!(search.reached(&|afcs| afcs.lateral == Lateral::GoAround));
    can_be_left(&search, &worlds[0].suite);
}

/// To find the first step that differs where one of these sums does, as for the
/// [flights](super::bits).
#[test]
#[ignore = "prints every step of the search, to compare two versions"]
fn every_step() {
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for installed in [worlds::WHOLE, worlds::BARE] {
        explore(&worlds::all(installed), &mut |way, sums| {
            writeln!(out, "{:x} {:x}{}", sums.flown, sums.timers, way()).unwrap();
        });
    }
}

/// From every state the button takes the autopilot off, the level key levels where there is
/// one, and two keys lead to a plain heading and altitude.
fn can_be_left(search: &Search, good: &Suite) {
    let situation = good.situation();
    let level_key = good.aircraft.autopilot.fit.level_key;
    for (afcs, way) in search.found.values() {
        let mut off = afcs.clone();
        off.press(AfcsKey::Disconnect, &situation).ok();
        assert!(!off.engaged, "the button after {way}");
        let mut plain = afcs.clone();
        if level_key {
            plain.press(AfcsKey::Level, &situation).ok();
            let levels = plain.lateral == Lateral::Level && plain.vertical == Vertical::Level;
            assert!(plain.engaged && levels, "level after {way}");
        }
        if plain.lateral != Lateral::Heading {
            plain.press(AfcsKey::Heading, &situation).ok();
        }
        if plain.vertical != Vertical::Altitude {
            plain.press(AfcsKey::Altitude, &situation).ok();
        }
        assert_eq!(
            (plain.lateral, plain.vertical),
            (Lateral::Heading, Vertical::Altitude),
            "heading and altitude after {way}"
        );
    }
}
