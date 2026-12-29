//! The face under a finger.

use super::*;
use crate::unit::Key;
use indicate_instrument_scene::{Cmd, SceneCmds};
use sim3x_avionics::command::Command;
use sim3x_avionics::demo::Flier;
use sim3x_avionics::suite::afcs::{Director, Flashing, Lateral, Lost, Vertical};

const NOW: Duration = Duration::from_secs(10);

fn face() -> Face {
    Face::new(Faces::load().unwrap())
}

fn knob_input(worked: Option<Worked>) -> Option<(Knob, KnobRing, i32)> {
    match worked? {
        Worked::Display(UnitInput::Turn {
            knob,
            ring,
            detents,
        }) => Some((knob, ring, detents)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_glass_is_touched_where_the_finger_is() {
    let mut face = face();
    let at = pt(SCREEN.x + 100.0, SCREEN.y + 50.0);
    let touch = |phase, at| {
        Some(Worked::Display(UnitInput::Touch {
            finger: 7,
            phase,
            at,
        }))
    };
    let down = face.finger(7, TouchPhase::Down, at, NOW);
    assert_eq!(down, touch(TouchPhase::Down, pt(100.0, 50.0)));
    let off = face.finger(7, TouchPhase::Move, pt(at.x, 0.0), NOW);
    assert_eq!(off, touch(TouchPhase::Move, pt(100.0, 0.0)));
    let up = face.finger(7, TouchPhase::Up, pt(at.x, 0.0), NOW);
    assert_eq!(up, touch(TouchPhase::Up, pt(100.0, 0.0)));
}

#[test]
fn a_finger_turns_the_ring_it_took_hold_of() {
    for (ring, radius) in [(KnobRing::Outer, 55.0), (KnobRing::Inner, 25.0)] {
        let mut face = face();
        let centre = knob_centre(Knob::Right);
        let on = |turn: f32| sim_glass::polar(centre, radius, turn * std::f32::consts::TAU);
        assert_eq!(face.finger(1, TouchPhase::Down, on(0.0), NOW), None);
        let mut turned = 0;
        for step in 1..=50_u8 {
            let at = on(f32::from(step) / 100.0 + 0.001);
            if let Some((knob, of, detents)) = knob_input(face.finger(1, TouchPhase::Move, at, NOW))
            {
                assert_eq!((knob, of), (Knob::Right, ring));
                turned += detents;
            }
        }
        assert_eq!(turned, 12, "half a turn of {ring:?}");
        assert_eq!(face.finger(1, TouchPhase::Up, on(0.5), NOW), None);
    }
}

#[test]
fn a_tap_presses_a_knob_and_the_wheel_of_a_mouse_turns_it() {
    let mut face = face();
    let centre = knob_centre(Knob::Left);
    face.finger(1, TouchPhase::Down, centre, NOW);
    assert_eq!(
        face.finger(1, TouchPhase::Up, centre, NOW),
        Some(Worked::Display(UnitInput::Press(Knob::Left)))
    );
    assert_eq!(
        knob_input(face.scroll(pt(centre.x, centre.y - 50.0), -2)),
        Some((Knob::Left, KnobRing::Outer, -2))
    );
}

#[test]
fn a_key_is_pressed_once_or_held() {
    let mut face = face();
    let (_, _, x) = layout::KEYS[3];
    let at = layout::key_rect(x).centre();
    face.finger(1, TouchPhase::Down, at, NOW);
    assert_eq!(face.held(NOW), None);
    assert_eq!(
        face.finger(1, TouchPhase::Up, at, NOW),
        Some(Worked::Display(UnitInput::Key(Key::Back)))
    );
    face.finger(1, TouchPhase::Down, at, NOW);
    let later = NOW + HOLD;
    let held = Some(Worked::Display(UnitInput::HoldKey(Key::Back)));
    assert_eq!(face.held(later), held);
    assert_eq!(face.held(later), None, "it is held once");
    assert_eq!(face.finger(1, TouchPhase::Up, at, later), None);
    face.finger(1, TouchPhase::Down, at, NOW);
    let beside = pt(at.x, at.y - 60.0);
    assert_eq!(face.finger(1, TouchPhase::Up, beside, NOW), None);
}

#[test]
fn the_keys_that_call_for_help_do_so_after_two_seconds() {
    for key in [Key::Nearest, Key::DirectTo] {
        let mut face = face();
        let of = |(other, ..): &&(Key, &str, f32)| *other == key;
        let (_, _, x) = layout::KEYS.iter().find(of).unwrap();
        let at = layout::key_rect(*x).centre();
        face.finger(1, TouchPhase::Down, at, NOW);
        let slow = NOW + Duration::from_millis(1_900);
        assert_eq!(face.held(slow), None);
        let pressed = Some(Worked::Display(UnitInput::Key(key)));
        assert_eq!(face.finger(1, TouchPhase::Up, at, slow), pressed);
        face.finger(1, TouchPhase::Down, at, NOW);
        let held = Some(Worked::Display(UnitInput::HoldKey(key)));
        assert_eq!(face.held(NOW + Duration::from_secs(2)), held);
    }
}

#[test]
fn three_keys_pressed_together_start_the_display_again() {
    let keys = [Key::Back, Key::Menu, Key::Nearest].map(|key| {
        let (_, _, x) = layout::KEYS.iter().find(|(of, _, _)| *of == key).unwrap();
        layout::key_rect(*x).centre()
    });
    for first in 0..3 {
        let mut face = face();
        let mut order = keys;
        order.rotate_left(first);
        let mut down = |id: u32| face.finger(id, TouchPhase::Down, order[id as usize], NOW);
        assert_eq!(
            [down(0), down(1), down(2)],
            [None, None, Some(Worked::Restart)]
        );
        // They do nothing else, whether they are let go or held on.
        assert_eq!(face.held(NOW + Duration::from_secs(3)), None);
        for (id, at) in (0..).zip(order) {
            assert_eq!(face.finger(id, TouchPhase::Up, at, NOW), None);
        }
        // Two are two keys, and one after the other are three.
        face.finger(0, TouchPhase::Down, order[0], NOW);
        assert_eq!(face.finger(1, TouchPhase::Down, order[1], NOW), None);
        let pressed = face.finger(0, TouchPhase::Up, order[0], NOW);
        assert!(matches!(pressed, Some(Worked::Display(UnitInput::Key(_)))));
        assert_eq!(face.finger(2, TouchPhase::Down, order[2], NOW), None);
    }
}

#[test]
fn the_switch_of_the_glide_is_there_where_it_is_fitted() {
    let mut face = face();
    let afcs = Shown::default();
    let at = layout::GLIDE.centre();
    let press = |face: &mut Face| {
        face.finger(1, TouchPhase::Down, at, NOW);
        face.finger(1, TouchPhase::Up, at, NOW)
    };
    face.draw(&afcs).unwrap();
    assert_eq!(press(&mut face), None);
    face.set_glide_switch(true);
    assert!(face.draw(&afcs).unwrap().is_some(), "it can be seen");
    assert_eq!(press(&mut face), Some(Worked::Glide));
}

#[test]
fn a_display_without_an_autopilot_has_no_controller() {
    let mut face = face();
    let afcs = Shown::default();
    face.draw(&afcs).unwrap();
    face.set_controller(false);
    assert!(face.draw(&afcs).unwrap().is_some(), "it can be seen");
    let (_, _, mode) = layout::MODE_KEYS[0];
    let (_, _, selector) = layout::SELECTORS[0];
    let (_, _, trim) = layout::TRIM[0];
    let wheel = layout::WHEEL.centre();
    let yoke = [layout::DISCONNECT.centre(), trim.centre()];
    for at in [mode, selector, wheel].into_iter().chain(yoke) {
        assert_eq!(face.finger(1, TouchPhase::Down, at, NOW), None);
        assert_eq!(face.finger(1, TouchPhase::Up, at, NOW), None);
        assert_eq!(face.scroll(at, 1), None);
    }
    face.set_glide_switch(true);
    let glide = layout::GLIDE.centre();
    face.finger(1, TouchPhase::Down, glide, NOW);
    let pressed = face.finger(1, TouchPhase::Up, glide, NOW);
    assert_eq!(
        pressed,
        Some(Worked::Glide),
        "the switch is the navigator's"
    );
}

#[test]
fn the_controller_gives_its_buttons_and_the_disconnect_button_both_ways() {
    let mut face = face();
    for (key, _, at) in layout::MODE_KEYS {
        assert_eq!(face.finger(1, TouchPhase::Down, at, NOW), None);
        assert_eq!(
            face.finger(1, TouchPhase::Up, at, NOW),
            Some(Worked::Autopilot(key))
        );
    }
    for (selector, _, centre) in layout::SELECTORS {
        let on = |turn: f32| sim_glass::polar(centre, 28.0, turn * std::f32::consts::TAU);
        assert_eq!(face.finger(1, TouchPhase::Down, on(0.0), NOW), None);
        let turned = face.finger(1, TouchPhase::Move, on(0.126), NOW);
        assert_eq!(turned, Some(Worked::Select(selector.turned(3))));
        assert_eq!(face.finger(1, TouchPhase::Up, on(0.126), NOW), None);
        face.finger(1, TouchPhase::Down, centre, NOW);
        let pressed = face.finger(1, TouchPhase::Up, centre, NOW);
        assert_eq!(pressed, Some(Worked::Select(selector.pressed())));
    }
    let red = layout::DISCONNECT.centre();
    let down = face.finger(1, TouchPhase::Down, red, NOW);
    assert_eq!(down, Some(Worked::Disconnect(true)));
    let up = face.finger(1, TouchPhase::Cancel, red, NOW);
    assert_eq!(up, Some(Worked::Disconnect(false)));
    for (toward, _, half) in layout::TRIM {
        let down = face.finger(1, TouchPhase::Down, half.centre(), NOW);
        assert_eq!(down, Some(Worked::Trim(toward)));
        let up = face.finger(1, TouchPhase::Up, red, NOW);
        assert_eq!(up, Some(Worked::Trim(0)));
    }
}

/// Where the face is lettered so.
fn lettered(letters: &str) -> Point {
    let drawn = face().draw(&Shown::default()).unwrap().unwrap();
    let mut commands = SceneCmds::new(&drawn.scene).unwrap();
    let place = commands.find_map(|command| match command.unwrap() {
        Cmd::Text { x, y, text, .. } if text == letters => Some(pt(x, y)),
        _ => None,
    });
    place.unwrap_or_else(|| panic!("no {letters}"))
}

/// What the guide has each button and knob do, by the letters in its figure.
#[test]
fn the_controller_does_what_is_lettered_on_it() {
    let mut face = face();
    for (letters, key) in [
        ("HDG", AfcsKey::Heading),
        ("TRK", AfcsKey::Track),
        ("NAV", AfcsKey::Navigation),
        ("APR", AfcsKey::Approach),
        ("AP", AfcsKey::Autopilot),
        ("FD", AfcsKey::Director),
        ("LVL", AfcsKey::Level),
        ("IAS", AfcsKey::Airspeed),
        ("VS", AfcsKey::VerticalSpeed),
        ("VNAV", AfcsKey::Descent),
        ("ALT", AfcsKey::Altitude),
        ("GA", AfcsKey::TakeoffGoAround),
    ] {
        let at = lettered(letters);
        face.finger(1, TouchPhase::Down, at, NOW);
        let given = face.finger(1, TouchPhase::Up, at, NOW);
        assert_eq!(given, Some(Worked::Autopilot(key)), "{letters}");
    }
    for (letters, turned, pressed) in [
        (
            "HDG / TRK",
            Select::TurnHeading(3),
            Select::HeadingToCurrent,
        ),
        (
            "ALT SEL",
            Select::TurnAltitude(3),
            Select::AltitudeToCurrent,
        ),
    ] {
        let below = lettered(letters);
        let centre = pt(below.x, below.y + 46.0);
        let on = |turn: f32| sim_glass::polar(centre, 28.0, turn * std::f32::consts::TAU);
        face.finger(1, TouchPhase::Down, on(0.0), NOW);
        let given = face.finger(1, TouchPhase::Move, on(0.126), NOW);
        assert_eq!(given, Some(Worked::Select(turned)), "{letters} turned");
        face.finger(1, TouchPhase::Up, on(0.126), NOW);
        face.finger(1, TouchPhase::Down, centre, NOW);
        let given = face.finger(1, TouchPhase::Up, centre, NOW);
        assert_eq!(given, Some(Worked::Select(pressed)), "{letters} pressed");
    }
}

#[test]
fn it_is_drawn_again_only_when_it_looks_different() {
    let mut face = face();
    let mut afcs = Shown::default();
    assert!(face.draw(&afcs).unwrap().is_some());
    assert!(face.draw(&afcs).unwrap().is_none());
    afcs.is_engaged = true;
    assert!(face.draw(&afcs).unwrap().is_some(), "a light came on");
    face.scroll(knob_centre(Knob::Left), 1);
    assert!(face.draw(&afcs).unwrap().is_some(), "a knob turned");
}

/// Whether the light of `key` is on with the autopilot as `afcs` has it.
fn light(key: AfcsKey, afcs: &Shown) -> bool {
    let key = |(index, _, _): &(AfcsKey, &str, Point)| *index == key;
    let index = layout::MODE_KEYS.iter().position(key).unwrap();
    Look::of(&face(), afcs).lit(index)
}

#[test]
fn the_wheel_is_rolled_up_to_lower_the_nose_and_down_to_raise_it() {
    let mut face = face();
    let middle = layout::WHEEL.centre();
    let rolled = |clicks| Some(Worked::Autopilot(AfcsKey::Wheel(clicks)));
    let to = |down: f32| pt(middle.x, middle.y + down);
    face.finger(1, TouchPhase::Down, middle, NOW);
    let up = face.finger(1, TouchPhase::Move, to(-3.0 * CLICK_PX), NOW);
    assert_eq!(up, rolled(-3));
    let down = face.finger(1, TouchPhase::Move, to(2.0 * CLICK_PX), NOW);
    assert_eq!(down, rolled(5));
    face.finger(1, TouchPhase::Up, to(2.0 * CLICK_PX), NOW);
    // The lettering says the same to a tap and to the wheel of a mouse.
    for (tapped, clicks) in [(to(-30.0), -1), (to(30.0), 1)] {
        face.finger(1, TouchPhase::Down, tapped, NOW);
        let click = face.finger(1, TouchPhase::Up, tapped, NOW);
        assert_eq!(click, rolled(clicks));
    }
    assert_eq!(face.scroll(middle, 2), rolled(-2), "away from the hand");
}

#[test]
fn the_light_of_a_mode_that_lost_its_source_flashes() {
    for (lateral, vertical, key) in [
        (Some(Lateral::Heading), None, AfcsKey::Heading),
        (Some(Lateral::Track), None, AfcsKey::Track),
        (Some(Lateral::Localizer), None, AfcsKey::Navigation),
        (Some(Lateral::Gps), None, AfcsKey::Navigation),
        (None, Some(Vertical::Glideslope), AfcsKey::Approach),
        (None, Some(Vertical::Glidepath), AfcsKey::Approach),
        (None, Some(Vertical::Descent), AfcsKey::Descent),
        (None, Some(Vertical::Airspeed), AfcsKey::Airspeed),
        (None, Some(Vertical::VerticalSpeed), AfcsKey::VerticalSpeed),
        (None, Some(Vertical::Altitude), AfcsKey::Altitude),
        (None, Some(Vertical::Level), AfcsKey::Level),
    ] {
        let others = layout::MODE_KEYS.iter().map(|(other, _, _)| *other);
        let others = others.filter(|other| *other != key && *other != AfcsKey::Director);
        let on = |flashing| Shown {
            director: Some(Director {
                flashing,
                ..Director::default()
            }),
            ..Shown::default()
        };
        assert!(!light(key, &on(Flashing::default())));
        let mut seen = [false; 2];
        for since in [200, 700, 1_300, 1_800].map(Duration::from_millis) {
            let afcs = on(Flashing {
                lost_lateral: lateral.map(|mode| Lost { mode, since }),
                lost_vertical: vertical.map(|mode| Lost { mode, since }),
                ..Flashing::default()
            });
            seen[usize::from(light(key, &afcs))] = true;
            let strays = others.clone().find(|other| light(*other, &afcs));
            assert_eq!(strays, None, "only its own");
        }
        assert_eq!(seen, [true, true], "{key:?}");
    }
}

#[test]
fn the_key_beside_a_flashing_light_puts_it_out_though_its_mode_has_nothing_to_follow() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let shines = |flier: &mut Flier| {
        (0..20).any(|_| {
            flier.fly(0.1);
            light(AfcsKey::Heading, &flier.suite.afcs.shown())
        })
    };
    flier.send(Command::Afcs(AfcsKey::Heading));
    assert!(shines(&mut flier));
    flier.fault = |sensed| {
        if let Some(attitude) = &mut sensed.attitude {
            attitude.heading_deg = None;
        }
    };
    assert!(shines(&mut flier), "it flashes");
    flier.send(Command::Afcs(AfcsKey::Heading));
    assert!(!shines(&mut flier));
}

#[test]
fn the_course_light_is_on_for_every_course_flown_or_armed() {
    let shown = |lateral| {
        let flown = Director {
            lateral,
            ..Director::default()
        };
        let armed = Director {
            lateral: Lateral::Roll,
            lateral_armed: Some(lateral),
            ..Director::default()
        };
        let [flown, armed] = [flown, armed].map(|director| {
            let director = Some(director);
            let shown = Shown {
                director,
                ..Shown::default()
            };
            light(AfcsKey::Navigation, &shown)
        });
        assert_eq!(flown, armed, "{lateral:?}");
        flown
    };
    for course in [
        Lateral::Gps,
        Lateral::Vor,
        Lateral::Localizer,
        Lateral::BackCourse,
    ] {
        assert!(shown(course), "{course:?}");
    }
    assert!(!shown(Lateral::Heading));
}

#[test]
fn nothing_on_the_face_lies_on_anything_else() {
    let mut places: Vec<sim_glass::Rect> =
        vec![SCREEN, layout::WHEEL, layout::DISCONNECT, layout::GLIDE];
    places.extend(layout::KEYS.map(|(_, _, x)| layout::key_rect(x)));
    places.extend(layout::MODE_KEYS.map(|(_, _, at)| layout::mode_key_rect(at)));
    places.extend(layout::TRIM.map(|(_, _, half)| half));
    let selector = layout::SELECTOR_RADIUS * 2.0;
    let selectors = layout::SELECTORS.map(|(_, _, at)| at);
    places.extend(selectors.map(|at| sim_glass::Rect::centred(at, selector, selector)));
    for knob in [Knob::Left, Knob::Right] {
        let across = layout::OUTER_RADIUS * 2.0;
        places.push(sim_glass::Rect::centred(knob_centre(knob), across, across));
    }
    for (index, a) in places.iter().enumerate() {
        assert!(a.x >= 0.0 && a.y >= 0.0);
        assert!(a.right() <= layout::WHOLE.w && a.bottom() <= layout::WHOLE.h);
        for b in places.iter().skip(index + 1) {
            let apart =
                a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
            assert!(apart, "{a:?} on {b:?}");
        }
    }
}
