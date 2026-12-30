//! The box over the attitude that says what the autopilot does.

use sim_glass::{Rect, Rgba8, Theme};

use sim3x_avionics::Command;
use sim3x_avionics::command::{Select, VnavCommand};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::afcs::{Afcs, AfcsKey, Vertical};
use sim3x_avionics::suite::fms::PlanCommand;
use sim3x_avionics::suite::vnav::VnavProfile;

use super::super::album::instruments::approaching;
use super::super::painted::Shape;
use super::{Crew, follow_localizer, full, layout};

/// The parts of the box: the autopilot at the left, the lateral modes in the middle and the
/// vertical ones at the right, with a white line between each two.
#[derive(Debug, Clone, Copy)]
enum Part {
    Autopilot,
    Lateral,
    Vertical,
}

/// Where the box and what stands beside it are.
fn band() -> Rect {
    let area = layout().area;
    Rect::new(area.x, area.y, area.w, 40.0)
}

/// Where the lines between the parts stand, from left to right.
fn dividers(crew: &Crew) -> Vec<f32> {
    let mut lines = crew.painted_in(band(), Theme::WHITE);
    lines.retain(|mark| {
        let [from, to] = mark.at.as_slice() else {
            return false;
        };
        mark.shape == Shape::Stroke && from.x == to.x && (to.y - from.y).abs() > 15.0
    });
    let mut lines: Vec<_> = lines.iter().map(|line| line.at[0].x).collect();
    lines.sort_by(f32::total_cmp);
    lines
}

fn place(crew: &Crew, part: Part) -> Rect {
    let band = band();
    let lines = dividers(crew);
    let [first, second] = lines.as_slice() else {
        panic!("the box has {} lines", lines.len());
    };
    let (from, to) = match part {
        Part::Autopilot => (band.x, *first),
        Part::Lateral => (*first, *second),
        Part::Vertical => (*second, band.right()),
    };
    Rect::new(from, band.y, to - from, band.h)
}

/// The colours of the letters of `word` in its `part` of the box and of the plate behind
/// them, on and off in turn.
fn looks_in(crew: &mut Crew, part: Part, word: &str) -> Vec<(Rgba8, Option<Rgba8>)> {
    let mut seen = Vec::new();
    for _ in 0..10 {
        crew.pass(0.1);
        let place = place(crew, part);
        let mut words = crew.words(word);
        words.retain(|mark| place.contains(mark.middle()));
        let [mark] = words.as_slice() else {
            panic!("{word} stands {} times at {part:?}", words.len());
        };
        let around = Rect::centred(mark.middle(), 44.0, 24.0);
        let plates = [Theme::RED, Theme::YELLOW, Theme::GREEN, Theme::WHITE];
        let behind = plates.into_iter().find(|colour| {
            let painted = crew.painted_in(around, *colour);
            painted.iter().any(|mark| mark.shape == Shape::Filled)
        });
        let look = (mark.colour, behind);
        if !seen.contains(&look) {
            seen.push(look);
        }
    }
    seen
}

fn looks(crew: &mut Crew, word: &str) -> Vec<(Rgba8, Option<Rgba8>)> {
    looks_in(crew, Part::Autopilot, word)
}

/// Letters on a plate, and between two flashes letters in the plate's colour.
fn flashes(crew: &mut Crew, word: &str, letters: Rgba8, plate: Rgba8) {
    let seen = looks(crew, word);
    in_turn(&seen, word, letters, plate);
}

fn in_turn(seen: &[(Rgba8, Option<Rgba8>)], word: &str, letters: Rgba8, plate: Rgba8) {
    assert_eq!(seen.len(), 2, "{word}: {seen:?}");
    assert!(seen.contains(&(letters, Some(plate))), "{word}: {seen:?}");
    assert!(seen.contains(&(plate, None)), "{word}: {seen:?}");
}

fn press(crew: &mut Crew, key: AfcsKey) {
    crew.flier.send(Command::Afcs(key));
    crew.pass(0.1);
}

#[test]
fn the_box_says_what_becomes_of_the_autopilot() {
    let mut crew = full();
    assert!(crew.words("AP").is_empty());
    press(&mut crew, AfcsKey::Autopilot);
    assert_eq!(looks(&mut crew, "AP"), [(Theme::GREEN, None)]);
    press(&mut crew, AfcsKey::Disconnect);
    flashes(&mut crew, "AP", Theme::BLACK, Theme::YELLOW);
    crew.pass(6.0);
    assert!(crew.words("AP").is_empty());

    press(&mut crew, AfcsKey::Autopilot);
    crew.flier.servos.available = false;
    crew.pass(0.2);
    flashes(&mut crew, "AP", Theme::WHITE, Theme::RED);
    press(&mut crew, AfcsKey::Acknowledge);
    // The director works on: the autopilot alone is crossed.
    assert_eq!(looks(&mut crew, "AP"), [(Theme::YELLOW, None)]);
    let arms = crew.painted_in(place(&crew, Part::Autopilot), Theme::RED);
    assert_eq!(arms.len(), 2, "both arms of the cross: {arms:?}");
}

/// There is nothing to divide while neither works (190-02472-00, the figures of the instruments
/// beside a page).
#[test]
fn the_box_is_empty_until_the_director_or_the_autopilot_works() {
    let mut crew = full();
    assert_eq!(dividers(&crew), []);
    press(&mut crew, AfcsKey::Director);
    assert_eq!(dividers(&crew).len(), 2);
    press(&mut crew, AfcsKey::Director);
    assert_eq!(dividers(&crew), []);
    // The autopilot that cannot fly is crossed in its part.
    crew.flier.servos.available = false;
    crew.pass(0.2);
    assert_eq!(dividers(&crew).len(), 2);
}

#[test]
fn a_lost_attitude_takes_the_director_with_the_autopilot() {
    let mut crew = full();
    press(&mut crew, AfcsKey::Autopilot);
    crew.flier.fault = |sensed| sensed.attitude = None;
    crew.pass(0.2);
    flashes(&mut crew, "AP", Theme::WHITE, Theme::RED);
    press(&mut crew, AfcsKey::Acknowledge);
    flashes(&mut crew, "AFCS", Theme::WHITE, Theme::RED);
    crew.flier.fault = |_| {};
    crew.pass(1.0);
    assert!(crew.words("AFCS").is_empty() && crew.words("AP").is_empty());
}

#[test]
fn each_mode_stands_in_its_part_white_while_it_waits_and_green_in_use() {
    let mut crew = approaching("I09", 12.0, 3.0, 1_900.0);
    follow_localizer(&mut crew);
    crew.flier.send(Command::Select(Select::Heading(101.0)));
    for key in [
        AfcsKey::Autopilot,
        AfcsKey::Heading,
        AfcsKey::Navigation,
        AfcsKey::VerticalSpeed,
    ] {
        press(&mut crew, key);
    }
    // The vertical speed gives its place to what waits.
    crew.pass(11.0);
    for (part, word, colour) in [
        (Part::Autopilot, "AP", Theme::GREEN),
        (Part::Lateral, "HDG", Theme::GREEN),
        (Part::Lateral, "LOC", Theme::WHITE),
        (Part::Vertical, "VS", Theme::GREEN),
        (Part::Vertical, "ALTS", Theme::WHITE),
    ] {
        let seen = looks_in(&mut crew, part, word);
        assert_eq!(seen, [(colour, None)], "{word}");
    }
    let vertical = place(&crew, Part::Vertical);
    let across = |word: &str| {
        let mut words = crew.words(word);
        words.retain(|mark| vertical.contains(mark.middle()));
        words[0].middle().x
    };
    assert!(across("VS") < across("ALTS"), "what waits stands behind");

    crew.flier.fault = |sensed| {
        if let Some(attitude) = &mut sensed.attitude {
            attitude.heading_deg = None;
        }
    };
    crew.pass(0.2);
    let seen = looks_in(&mut crew, Part::Lateral, "HDG");
    in_turn(&seen, "HDG", Theme::BLACK, Theme::YELLOW);
    // The plate of the lost mode reaches close to it.
    let instead = looks_in(&mut crew, Part::Lateral, "ROL");
    assert!(instead.iter().all(|(letters, _)| *letters == Theme::GREEN));
}

#[test]
fn a_descent_is_white_until_its_path_is_met_and_green_on_it() {
    let mut crew = full();
    crew.flier = Flier::at(270.0, 9.0, 90.0);
    crew.flier.altitude_ft = 3_000.0;
    crew.on_own_plan();
    let field = crew.flier.world.named("KTST", crew.flier.at).remove(0);
    let descent = VnavProfile {
        waypoint: "KTST".to_owned(),
        rate_fpm: 500.0,
        altitude_ft: 1_500.0,
        above_waypoint: false,
        before_nm: 0.0,
    };
    for command in [
        Command::Plan(PlanCommand::DirectTo(Box::new(field), None)),
        Command::Vnav(VnavCommand::Set(Some(descent))),
        Command::Select(Select::Altitude(1_000.0)),
    ] {
        crew.flier.send(command);
    }
    crew.pass(0.3);
    for key in [
        AfcsKey::Autopilot,
        AfcsKey::Navigation,
        AfcsKey::Altitude,
        AfcsKey::Descent,
    ] {
        press(&mut crew, key);
    }
    for (word, colour) in [("ALT", Theme::GREEN), ("VNAV", Theme::WHITE)] {
        let seen = looks_in(&mut crew, Part::Vertical, word);
        assert_eq!(seen, [(colour, None)], "{word}");
    }
    let on_path = |flier: &Flier| flier.suite.afcs.vertical() == Some(Vertical::Descent);
    assert!(crew.flier.fly_until(300.0, on_path));
    // For ten seconds a change that came by itself flashes.
    crew.pass(11.0);
    let seen = looks_in(&mut crew, Part::Vertical, "VNAV");
    assert_eq!(seen, [(Theme::GREEN, None)]);
}

/// Page 349, whose figure has black letters on a white plate.
#[test]
fn the_test_of_the_servos_is_told_in_black_on_white() {
    let mut crew = full();
    crew.flier.uptime_s = 1.0;
    crew.flier.suite.afcs = Afcs::of(&crew.flier.suite.aircraft);
    crew.pass(0.1);
    let seen = looks(&mut crew, "PFT");
    assert_eq!(seen, [(Theme::BLACK, Some(Theme::WHITE))]);
    crew.pass(10.0);
    assert!(crew.words("PFT").is_empty());
}

/// Pages 302, 308 and 309: a mode that came by itself flashes in green for ten seconds. The
/// altitude has no figure while it is captured, as in the figure, and has one while it is
/// held.
#[test]
fn an_altitude_flashes_in_green_as_it_is_captured_and_as_it_is_held() {
    let mut crew = full();
    crew.flier.send(Command::Select(Select::Altitude(3_600.0)));
    crew.flier.thrust += 1.0;
    let climb = [
        AfcsKey::Autopilot,
        AfcsKey::VerticalSpeed,
        AfcsKey::Wheel(6),
    ];
    for key in climb {
        press(&mut crew, key);
    }
    let in_mode = |crew: &mut Crew, mode: Vertical| {
        let mode = move |flier: &Flier| flier.suite.afcs.vertical() == Some(mode);
        assert!(crew.flier.fly_until(300.0, mode));
    };
    let figures = |crew: &Crew| {
        let part = place(crew, Part::Vertical);
        let mut words = crew.words("3600");
        words.retain(|mark| part.contains(mark.middle()));
        words.len()
    };
    in_mode(&mut crew, Vertical::SelectedCapture);
    let seen = looks_in(&mut crew, Part::Vertical, "ALTS");
    in_turn(&seen, "ALTS", Theme::BLACK, Theme::GREEN);
    let seen = looks_in(&mut crew, Part::Vertical, "ALT");
    assert!(seen.iter().all(|(letters, _)| *letters == Theme::WHITE));
    assert_eq!(figures(&crew), 0);
    in_mode(&mut crew, Vertical::Altitude);
    let seen = looks_in(&mut crew, Part::Vertical, "ALT");
    in_turn(&seen, "ALT", Theme::BLACK, Theme::GREEN);
    assert_eq!(figures(&crew), 1);
    crew.pass(10.0);
    let seen = looks_in(&mut crew, Part::Vertical, "ALT");
    assert_eq!(seen, [(Theme::GREEN, None)]);
}

/// Pages 303 and 349: in yellow whichever of the two parts it stood in.
#[test]
fn a_vertical_mode_that_lost_its_data_flashes_in_yellow() {
    let mut crew = full();
    press(&mut crew, AfcsKey::Director);
    press(&mut crew, AfcsKey::VerticalSpeed);
    crew.flier.fault = |sensed| sensed.air = None;
    crew.pass(0.2);
    let seen = looks_in(&mut crew, Part::Vertical, "VS");
    in_turn(&seen, "VS", Theme::BLACK, Theme::YELLOW);
    crew.pass(10.0);
    let seen = looks_in(&mut crew, Part::Vertical, "PIT");
    assert_eq!(seen, [(Theme::GREEN, None)]);
}

/// Page 317: they are lettered as the lateral and as the vertical mode.
#[test]
fn takeoff_and_going_around_stand_in_both_parts() {
    for (on_ground, name) in [(true, "TO"), (false, "GA")] {
        let mut crew = full();
        if on_ground {
            crew.flier.fault = |sensed| sensed.on_ground = true;
        }
        crew.pass(0.2);
        press(&mut crew, AfcsKey::TakeoffGoAround);
        for part in [Part::Lateral, Part::Vertical] {
            let seen = looks_in(&mut crew, part, name);
            assert_eq!(seen, [(Theme::GREEN, None)], "{name} at {part:?}");
        }
    }
}

/// What happens to the autopilot, and how many marks are left.
type Case = (&'static str, fn(&mut Crew), usize);

/// The marks say where the servos begin to push. They go while these fly the aircraft, while
/// there are none, while the button on the yoke is held and with protection turned off.
#[test]
fn the_limits_of_envelope_protection_are_green_and_shown_while_it_can_push() {
    let cases: [Case; 6] = [
        ("by hand", |_| {}, 2),
        ("autopilot", |crew| press(crew, AfcsKey::Autopilot), 0),
        ("no servos", |crew| crew.flier.servos.available = false, 0),
        (
            "button held",
            |crew| crew.flier.servos.disconnect_held = true,
            0,
        ),
        ("off", |crew| press(crew, AfcsKey::Protection(false)), 0),
        (
            "on again",
            |crew| {
                press(crew, AfcsKey::Protection(false));
                press(crew, AfcsKey::Protection(true));
            },
            2,
        ),
    ];
    let round = Rect::centred(layout().centre, 330.0, 300.0);
    for (name, happens, shown) in cases {
        let mut crew = full();
        let marks = |crew: &Crew| {
            let mut bars = crew.painted_in(round, Theme::GREEN);
            bars.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 4);
            bars.len()
        };
        assert_eq!(marks(&crew), 2, "{name}, before");
        happens(&mut crew);
        crew.pass(0.3);
        assert_eq!(marks(&crew), shown, "{name}");
    }
}
