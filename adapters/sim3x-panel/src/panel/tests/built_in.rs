//! The panel in a cockpit that has its screen, its knobs and its keys built in.

use sim_glass::{Knob, KnobRing, TouchPhase};
use sim3x::face::{Handle, Move};
use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::suite::afcs::AfcsKey;

use super::*;

/// The screen of the cockpit, which has not the pixels that the display has.
const IN_COCKPIT: [u32; 2] = [1_024, 614];

fn built_in() -> Bench {
    let mut bench = Bench::new();
    bench.panel.seen(false, Some(IN_COCKPIT));
    bench.draw();
    assert_eq!(bench.panel.failure(), None);
    bench
}

fn is_flown_by(bench: &Bench) -> bool {
    bench.panel.is_flown_by(&bench.flier.suite)
}

/// Its picture is as large as the cockpit has it, in the window too when it is seen in both.
#[test]
fn the_picture_is_as_large_as_the_screen_in_the_cockpit() {
    let mut bench = built_in();
    assert_eq!(bench.panel.screen().1, IN_COCKPIT);
    let lit = bench.seen().rows.chunks(4).any(|px| px[..3] != [0; 3]);
    assert!(lit, "the screen is dark");

    bench.panel.seen(true, Some(IN_COCKPIT));
    bench.draw();
    assert_eq!(bench.panel.screen().1, IN_COCKPIT);

    bench.panel.seen(true, None);
    bench.draw();
    assert_ne!(bench.panel.screen().1, IN_COCKPIT);
}

/// What the crew touches in the cockpit is what they would in the window.
#[test]
fn a_finger_on_the_glass_finds_what_is_drawn_there() {
    let mut bench = built_in();
    let mut other = Bench::new();
    other.draw();
    let first = bench.seen();
    // The bar with the page's name is along the foot; the places are of the display.
    let on_display = [1_180.0_f32, 740.0];
    let at = [
        f64::from(on_display[0]) * f64::from(IN_COCKPIT[0]) / f64::from(SCREEN_PX[0]),
        f64::from(on_display[1]) * f64::from(IN_COCKPIT[1]) / f64::from(SCREEN_PX[1]),
    ];
    let in_window = other.panel.window_px_of(on_display);
    for phase in [TouchPhase::Down, TouchPhase::Up] {
        let shown = (&bench.flier.suite, &bench.flier.world as _);
        let asked = bench.panel.finger_on_screen(1, phase, at, shown);
        let shown = (&other.flier.suite, &other.flier.world as _);
        assert_eq!(asked, other.panel.finger(1, phase, in_window, shown));
    }
    bench.draw();
    other.panel.seen(false, Some(IN_COCKPIT));
    other.draw();
    let now = bench.seen();
    assert!(now.rows != first.rows, "nothing was touched");
    assert!(now.rows == other.seen().rows, "another place was touched");
}

#[test]
fn a_hand_in_the_cockpit_works_the_display_and_the_autopilot() {
    let mut bench = built_in();
    let first = bench.seen();
    let shown = (&bench.flier.suite, &bench.flier.world as _);
    let pages = Handle::Ring(Knob::Right, KnobRing::Outer);
    let mut hand = |handle, how| bench.panel.move_handle(handle, how, shown);
    assert_eq!(hand(pages, Move::Turn(2)), []);
    let turn = CrewAction::Command(Command::Select(Select::TurnHeading(3)));
    assert_eq!(hand(Handle::Heading, Move::Turn(3)), [turn]);
    let director = Handle::Mode(AfcsKey::Director);
    assert_eq!(hand(director, Move::Press), []);
    let on = CrewAction::Command(Command::Afcs(AfcsKey::Director));
    assert_eq!(hand(director, Move::Release), [on]);
    bench.draw();
    assert!(bench.seen().rows != first.rows, "another page");
}

/// The instruments beside it can be put away only while it has all that they show.
#[test]
fn it_is_flown_by_only_while_it_shows_what_one_flies_by() {
    let mut bench = built_in();
    assert!(is_flown_by(&bench));

    bench.flier.fault = |sensed| sensed.attitude = None;
    bench.flier.fly(5.0);
    bench.draw();
    assert!(!is_flown_by(&bench), "without the attitude");

    bench.flier.fault = |sensed| sensed.air = None;
    bench.flier.fly(5.0);
    bench.draw();
    assert!(
        !is_flown_by(&bench),
        "without the airspeed and the altitude"
    );

    bench.flier.fault = |_| {};
    bench.flier.fly(5.0);
    bench.draw();
    assert!(is_flown_by(&bench));
    bench.panel.display.out_of_order().unwrap();
    assert!(!is_flown_by(&bench), "crossed out");
}

#[test]
fn a_panel_at_its_startup_page_is_not_flown_by() {
    let mut bench = Bench::new();
    bench.panel = pollster::block_on(Panel::new(&bench.gpu.device)).unwrap();
    bench.draw();
    assert!(!is_flown_by(&bench));
}
