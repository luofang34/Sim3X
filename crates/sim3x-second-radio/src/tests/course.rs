use sim3x_lines::{Direction, Guidance, NavSignal, Offset};

use super::*;

/// A unit with the needle, on a range with the aircraft on `radial` and `course` selected.
fn on_radial(radial: f64, course: u16) -> Bench {
    let mut bench = selected(course, Setup::default());
    bench.inputs.nav_active = Some(NavSignal {
        channel: nav(117_400),
        ident: None,
        guidance: Guidance::Vor {
            radial: Direction::new(radial).unwrap(),
        },
        distance: None,
    });
    bench.wait(STEP_S);
    bench
}

/// A unit with the needle and `course` selected, and nothing received.
fn selected(course: u16, setup: Setup) -> Bench {
    let memory = Memory {
        function: Function::Cdi,
        course: Course::new(course),
        ..kept()
    };
    Bench::of(memory, setup)
}

fn needle(bench: &Bench) -> CourseView {
    match bench.nav_view().lower {
        Lower::Cdi(needle) => needle,
        other => panic!("{other:?}"),
    }
}

/// Whether the pointer points up, how far right it stands, and what stands beside it.
fn pointer(bench: &Bench) -> (bool, f64, Option<Option<u16>>) {
    let pointer = needle(bench).pointer.unwrap();
    let beyond = pointer.beyond.map(|beyond| beyond.degrees);
    (pointer.is_to, pointer.right, beyond)
}

fn course(bench: &Bench) -> u16 {
    bench.radio.memory().course.get()
}

/// Gives the knob to the course.
fn adjusting(mut bench: Bench) -> Bench {
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.double(), ["OBS", "Adjust", "Push NAV"]);
    bench
}

// 190-02766-02, "CDI"
#[test]
fn the_pointer_is_the_aircraft_and_the_bar_is_the_course() {
    for (radial, course, expected) in [
        // Away from the station: a radial beyond the course is one to the right of it.
        (10.0, 10, (false, 0.0, None)),
        (15.0, 10, (false, 5.0, None)),
        (3.0, 10, (false, -7.0, None)),
        (358.0, 3, (false, -5.0, None)),
        // Towards it left and right change over: north of the station and bound south, the
        // aircraft is west of a course that comes from a little east of north.
        (0.0, 180, (true, 0.0, None)),
        (0.0, 182, (true, 2.0, None)),
        (4.0, 180, (true, -4.0, None)),
        (358.0, 180, (true, 2.0, None)),
    ] {
        let bench = on_radial(radial, course);
        assert_eq!(pointer(&bench), expected, "{radial} on {course}");
        assert_eq!(needle(&bench).kind.value, "VOR");
    }
}

/// The pointer changes over where the course is abeam of the station.
#[test]
fn it_points_to_the_station_on_one_half_and_from_it_on_the_other() {
    let is_to = |radial| pointer(&on_radial(radial, 90)).0;
    assert_eq!([1.0, 90.0, 179.0].map(is_to), [false; 3]);
    assert_eq!([181.0, 270.0, 359.0].map(is_to), [true; 3]);
}

// 190-02766-02, "Off Scale Indication"
#[test]
fn beyond_the_scale_it_parks_at_the_end_with_the_degrees_beside_it() {
    for (radial, course, expected) in [
        (21.0, 10, (false, 11.0, None)),
        (22.0, 10, (false, 11.0, Some(Some(12)))),
        (300.0, 10, (false, -11.0, Some(Some(70)))),
        (0.0, 192, (true, 11.0, Some(Some(12)))),
        (0.0, 168, (true, -11.0, Some(Some(12)))),
    ] {
        let bench = on_radial(radial, course);
        assert_eq!(pointer(&bench), expected, "{radial} on {course}");
    }
}

#[test]
fn a_localizer_moves_it_by_its_beam_and_not_by_the_course() {
    let on_beam = |right: f64, course| {
        let mut memory = selected(course, Setup::default()).radio.memory();
        memory.nav.channels.active = nav(110_300);
        let mut bench = Bench::of(memory, Setup::default());
        bench.inputs.nav_active = Some(NavSignal {
            channel: nav(110_300),
            ident: None,
            guidance: Guidance::Localizer {
                course: Direction::new(312.0).unwrap(),
                right: Offset::new(right).unwrap(),
                up: None,
            },
            distance: None,
        });
        bench.wait(STEP_S);
        bench
    };
    // The beam to the right of the aircraft is the aircraft to the left of it.
    assert_eq!(pointer(&on_beam(1.25, 312)), (true, -5.5, None));
    assert_eq!(pointer(&on_beam(-2.5, 10)), (true, 11.0, None));
    let away = on_beam(3.0, 312);
    assert_eq!(pointer(&away), (true, -11.0, Some(None)));
    assert_eq!(needle(&away).kind.value, "LOC");
    let mut away = adjusting(away);
    assert_eq!(away.names(), ["", "Back"], "no bearing leads to it");
    away.act(Action::Inner(1)).unwrap();
}

/// Every way to have no signal: nothing on the air, a station on the channel before, a failed
/// receiver.
#[test]
fn without_a_signal_there_is_no_pointer() {
    let lost: [fn(&mut Bench); 3] = [
        |bench| bench.inputs.nav_active = None,
        |bench| {
            bench.press(Key::DoubleKnob).unwrap();
            bench.press(Key::DoubleKnob).unwrap();
            bench.press(Key::Transfer).unwrap();
            bench.press(Key::DoubleKnob).unwrap();
        },
        |bench| bench.inputs.nav_failed = true,
    ];
    for lose in lost {
        let mut bench = on_radial(10.0, 10);
        lose(&mut bench);
        bench.wait(STEP_S);
        let needle = needle(&bench);
        assert_eq!(needle.pointer, None);
        assert_eq!((needle.course.value.get(), needle.kind.value), (10, "VOR"));
        assert_eq!(needle.kind.ink, Ink::Grey);
        let bench = adjusting(bench);
        assert_eq!(bench.names()[0], "", "and no way straight to it");
    }
}

// 190-02766-02, "Specify an OBS Course"
#[test]
fn both_parts_of_the_knob_turn_the_course_round_the_rose() {
    let mut bench = adjusting(on_radial(10.0, 360));
    assert_eq!(needle(&bench).look, Look::Framed);
    assert_eq!(needle(&bench).course.ink, Ink::Cyan);
    for (action, expected) in [
        (Action::Inner(1), 1),
        (Action::Inner(-2), 359),
        (Action::Outer(2), 19),
        (Action::Outer(-2), 359),
        (Action::Outer(36), 359),
        (Action::Inner(1), 360),
    ] {
        bench.act(action).unwrap();
        assert_eq!(course(&bench), expected, "{action:?}");
    }
    bench.press(Key::DoubleKnob).unwrap();
    assert!(matches!(bench.nav_view().lower, Lower::Standby { .. }));
}

#[test]
fn the_course_gives_the_knob_back_after_thirty_seconds_and_is_kept_without_power() {
    let mut bench = adjusting(on_radial(10.0, 45));
    bench.act(Action::Inner(3)).unwrap();
    bench.wait(29.75);
    assert_eq!(needle(&bench).look, Look::Framed);
    bench.wait(STEP_S);
    assert_eq!(needle(&bench).look, Look::Plain);
    assert_eq!(bench.view().com.standby.look, Look::Framed);
    bench.lose_supply(1.0);
    assert_eq!(course(&bench), 48);
}

// 190-02766-02, "Direct Course Option"
#[test]
fn the_soft_key_selects_the_course_straight_to_the_range() {
    for (radial, straight) in [(3.0, 183), (180.0, 360), (359.6, 180)] {
        let mut bench = adjusting(on_radial(radial, 90));
        assert_eq!(bench.names(), ["Direct CRS", "Back"]);
        bench.press(Key::UpperSoft).unwrap();
        assert_eq!(course(&bench), straight);
        let (is_to, right, _) = pointer(&bench);
        assert!(is_to && right.abs() <= 0.5, "{radial}: {right}");
    }
}

// 190-02766-02, "Customize Display Layout"
#[test]
fn choosing_the_needle_in_the_menu_gives_it_the_knob_where_a_course_has_to_be_entered() {
    let choose = |mut bench: Bench| {
        bench.press(Key::Menu).unwrap();
        bench.act(Action::Inner(4)).unwrap();
        bench.press(Key::DoubleKnob).unwrap();
        let looks = [Key::UpperSoft, Key::LowerSoft].map(|leave| {
            let mut bench = bench;
            bench.press(leave).unwrap();
            (needle(&bench).look, bench.view().com.standby.look)
        });
        assert_eq!(looks[0], looks[1], "however the menu is left");
        looks[0]
    };
    assert_eq!(choose(Bench::new()), (Look::Framed, Look::Plain));
    // A localizer has a course of its own.
    let mut memory = kept();
    memory.nav.channels.active = nav(110_300);
    let bench = Bench::of(memory, Setup::default());
    assert_eq!(choose(bench), (Look::Plain, Look::Framed));
    let bench = Bench::of(kept(), told());
    assert_eq!(choose(hearing(bench, 77)), (Look::Plain, Look::Framed));
}

/// An installation where an indicator beside the unit tells it the course.
fn told() -> Setup {
    Setup {
        hears_course: true,
        ..Setup::default()
    }
}

fn hearing(mut bench: Bench, degrees: u16) -> Bench {
    bench.inputs.course = Some(Course::new(degrees));
    bench.wait(STEP_S);
    bench
}

// 190-02766-02, "CDI" and "OBS Source Lost"
#[test]
fn a_course_that_an_indicator_tells_is_not_turned_until_that_is_lost() {
    let mut bench = hearing(selected(10, told()), 77);
    assert_eq!(needle(&bench).course.value.get(), 77);
    assert_eq!(bench.told(), []);
    assert_eq!(bench.double(), ["Freq", "", "Push NAV"]);
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.names(), ["Find NAV", "NAV VOL"]);
    bench.press(Key::DoubleKnob).unwrap();
    bench.inputs.course = None;
    bench.wait(STEP_S);
    assert_eq!(bench.told(), [Message::CourseLost]);
    let mut bench = adjusting(bench);
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(course(&bench), 78);
    // Without such an indicator nothing is lost.
    let bench = selected(10, Setup::default());
    assert_eq!(bench.told(), []);
}

// 190-02766-02, "CDI"
#[test]
fn while_the_standby_is_listened_to_the_needle_stands_above_it() {
    let mut bench = on_radial(15.0, 10);
    assert_eq!(bench.nav_view().between, None);
    bench.press(Key::DoubleKnob).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.nav_view().between, None, "it is being tuned");
    bench.press(Key::Monitor).unwrap();
    let view = bench.nav_view();
    let needle = view.between.unwrap();
    assert_eq!(needle.pointer.unwrap().right, 5.0);
    assert!(matches!(
        view.lower,
        Lower::Standby {
            radial: Some(_),
            ..
        }
    ));
}
