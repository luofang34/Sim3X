//! The needle of the course on the screen.

use indicate_instrument_scene::{Cmd, SceneCmds};
use sim3x_lines::{Direction, Guidance, NavSignal, Offset};
use sim3x_second_radio::{Course, Function};

use super::*;

/// A unit with the needle and `course` selected, on `khz` with `guidance` from there.
fn needle(khz: u32, course: u16, guidance: Option<Guidance>) -> Bench {
    let mut bench = Bench::new();
    let mut memory = bench.unit.memory();
    memory.function = Function::Cdi;
    memory.vor_info = VorInfo::To;
    memory.course = Course::new(course);
    let channel = NavChannel::new(khz).unwrap();
    memory.nav.channels.active = channel;
    bench.unit = SecondRadio::remembered(memory, Setup::default());
    bench.told(|inputs| {
        inputs.nav_active = guidance.map(|guidance| NavSignal {
            channel,
            ident: None,
            guidance,
            distance: None,
        });
    })
}

fn on_radial(radial: f64, course: u16) -> Bench {
    let radial = Direction::new(radial).unwrap();
    needle(117_400, course, Some(Guidance::Vor { radial }))
}

fn localizer(right: f64) -> Bench {
    let guidance = Guidance::Localizer {
        course: Direction::new(312.0).unwrap(),
        right: Offset::new(right).unwrap(),
        up: None,
    };
    needle(110_300, 312, Some(guidance))
}

/// The standby is listened to, so the needle stands above it.
pub(super) fn monitored() -> Bench {
    on_radial(5.0, 10)
        .pressed(Key::DoubleKnob)
        .pressed(Key::DoubleKnob)
        .act(&[Action::Outer(4)])
        .pressed(Key::Monitor)
}

pub(super) fn shots() -> Vec<(&'static str, Bench)> {
    vec![
        ("second_radio_cdi_to", on_radial(0.0, 176)),
        ("second_radio_cdi_from", on_radial(3.0, 10)),
        (
            "second_radio_cdi_obs",
            on_radial(0.0, 182).pressed(Key::DoubleKnob),
        ),
        ("second_radio_cdi_beyond_left", on_radial(20.0, 32)),
        ("second_radio_cdi_beyond_right", on_radial(160.0, 32)),
        ("second_radio_cdi_localizer", localizer(1.0)),
        ("second_radio_cdi_localizer_beyond", localizer(3.0)),
        ("second_radio_cdi_no_signal", needle(117_400, 360, None)),
        ("second_radio_cdi_monitor", monitored()),
    ]
}

/// The pointer: where it stands from the bar in the middle, and whether it points up.
fn pointer(bench: &Bench) -> Option<(f32, bool)> {
    let middle = rect(Layout::of(false).nav_lower.unwrap()).centre().x;
    let frame = bench.picture(&mut faces());
    let mut found = Vec::new();
    for slot in frame.sheets.iter().flat_map(|sheet| &sheet.scenes) {
        let mut ink = Theme::BLACK;
        for command in SceneCmds::new(&slot.scene).unwrap() {
            match command.unwrap() {
                Cmd::FillColor { color } => ink = color,
                Cmd::Polygon { points, .. } if ink == Theme::GREEN => {
                    let points: Vec<_> = points.iter().collect();
                    let [tip, right, left] = points[..] else {
                        continue;
                    };
                    // The arrow beside it lies on its side.
                    if (right[1] - left[1]).abs() < 0.1 {
                        found.push((slot.rect.x + tip[0] - middle, tip[1] < left[1]));
                    }
                }
                _ => {}
            }
        }
    }
    assert!(found.len() < 2, "{found:?}");
    found.pop()
}

#[test]
fn the_pointer_stands_at_the_side_where_the_aircraft_is() {
    // Five degrees are a circle: that is what the scale is read by.
    let half = rect(Layout::of(false).nav_lower.unwrap()).w / 2.0;
    let circle = half * 5.0 / 11.0;
    for (bench, x, is_up) in [
        (on_radial(15.0, 10), circle, false),
        (on_radial(5.0, 10), -circle, false),
        (on_radial(0.0, 185), circle, true),
        (on_radial(60.0, 10), half, false),
    ] {
        let (at, points_up) = pointer(&bench).unwrap();
        assert!((at - x).abs() < 0.6, "{at} for {x}");
        assert_eq!(points_up, is_up);
    }
}

/// Nothing that could be read as a needle in the middle where nothing is received.
#[test]
fn without_a_signal_only_the_course_stands_there() {
    let bench = needle(117_400, 10, None);
    assert_eq!(pointer(&bench), None);
    let ink = bench.ink();
    let window = rect(Layout::of(false).nav_lower.unwrap());
    let window = sim_glass::Rect::new(window.x, window.y + PLACE.y, window.w, window.h);
    let white = |shape: &&super::super::ink::Shape| {
        shape.colour == Theme::WHITE && lies_in(shape.over, window)
    };
    // The one ring that is left is the sign for degrees.
    assert_eq!(ink.fills.iter().filter(white).count(), 0);
    assert_eq!(ink.strokes.iter().filter(white).count(), 1);
    assert_eq!(ink.word("VOR").colour, Theme::DISABLED);
    assert!(ink.says("OBS") && ink.says("010"));
}

#[test]
fn how_far_beyond_the_scale_it_is_stands_beside_it() {
    assert!(on_radial(60.0, 10).ink().says("50"));
    let ink = localizer(3.0).ink();
    assert!(ink.says("LOC"));
    assert!(!ink.says("13"), "it has no degrees of the scale");
}
