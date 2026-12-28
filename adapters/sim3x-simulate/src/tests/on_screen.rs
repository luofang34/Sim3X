//! The panel in the simulator's cockpit, worked by hand.

use sim3x_avionics::suite::fms::PlanSource;
use sim3x_panel::CrewAction;
use simulate_app::{Finger, FingerPhase};

use super::*;

#[path = "../../../sim3x-aircraft/src/tests/shown/screen.rs"]
mod screen;

use screen::{ALL, Aboard, Page, Screen};

const WINDOW: [u32; 2] = [1_280, 800];

/// What the display draws from.
fn aboard(bench: &Bench) -> Aboard<'_> {
    let deck = deck(bench).unwrap();
    (deck.suite(), deck.database())
}

fn tap(bench: &mut Bench, id: u64, at_px: [f64; 2]) -> [bool; 2] {
    [FingerPhase::Down, FingerPhase::Up].map(|phase| bench.touch(Finger { id, phase, at_px }))
}

#[test]
fn fingers_and_the_wheel_work_the_panel_where_it_is_shown() {
    let equipment = install(Equipment::default(), Options::default());
    let bench = Bench::with_screen(equipment, WINDOW).unwrap();
    let mut bench = bench.expect("a graphics adapter");
    fly(&mut bench, 0.5);
    let above = [640.0, 60.0];
    assert!(!bench.turn([640.0, 700.0], 1.0), "it is not drawn yet");
    // On its screen in the cockpit the wheel is for the knobs beside it.
    bench.look(0.0, -20.0);
    bench.draw_blocking(2).unwrap();
    assert_eq!(panel(&mut bench).panel().unwrap().failure(), None);
    let on_glass = bench.seen_at("main_display", [640.0, 400.0]).unwrap();
    assert_eq!(tap(&mut bench, Finger::MOUSE, above), [false; 2]);
    assert_eq!(tap(&mut bench, Finger::MOUSE, on_glass), [true; 2]);
    assert!(!bench.turn(on_glass, 1.0));
    // Called into the window, it has them both.
    bench.next_panel_size();
    bench.draw_blocking(1).unwrap();
    let on_screen = panel(&mut bench)
        .panel()
        .unwrap()
        .window_px_of([640.0, 400.0]);
    assert_eq!(tap(&mut bench, Finger::MOUSE, above), [false; 2]);
    assert_eq!(tap(&mut bench, Finger::MOUSE, on_screen), [true; 2]);
    // The low bits of a long number a system gives a finger are enough to know it by.
    assert_eq!(tap(&mut bench, u64::MAX - 7, on_screen), [true; 2]);
    assert!(bench.turn(on_screen, 1.0));
    assert!(!bench.turn(above, 1.0));
    bench.next_panel_size();
    bench.draw_blocking(1).unwrap();
    assert!(bench.turn(above, 1.0), "it fills the window");
}

/// On the display itself, so that no graphics adapter is needed.
#[test]
fn a_finger_answers_for_the_route_that_the_tablet_sends() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.5);
    let own = Command::Plan(PlanCommand::Source(PlanSource::Internal));
    deck_mut(&mut bench).command(own).unwrap();
    let mut screen = Screen::on(Page::Map, aboard(&bench));
    for (route, answer, stored, flown) in [
        (["KDOV", "KPHL"], "Ignore", 0, &[][..]),
        (["ENO", "KILG"], "Store", 1, &[]),
        (["KDOV", "KILG"], "Activate", 1, &["KDOV", "KILG"]),
    ] {
        bench.enter_on_tablet(&route);
        bench.attend();
        assert!(suite(&bench).fms.received.is_some());
        screen.look(aboard(&bench));
        for command in screen.press(answer, aboard(&bench)) {
            deck_mut(&mut bench).work(CrewAction::Command(command));
        }
        let fms = &suite(&bench).fms;
        assert!(fms.received.is_none(), "{route:?} is answered for");
        assert_eq!(fms.stored.len(), stored, "{route:?}");
        assert_eq!(on_panel(&bench), flown);
        screen.look(aboard(&bench));
        assert!(!screen.words(ALL).contains(&answer), "the window is gone");
    }
}
