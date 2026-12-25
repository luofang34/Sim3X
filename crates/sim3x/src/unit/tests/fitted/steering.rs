//! An autopilot of another maker, which the display tells where to turn.

use sim_glass::{Knob, Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::command::{Command, NavCommand, Select};
use sim3x_avionics::suite::nav::NavSource;

use super::super::crew::Crew;
use super::super::instruments::layout;
use super::super::painted::{Mark, Shape};
use super::aboard;
use crate::unit::Key;
use crate::unit::act::{Act, Popup, Setup};

const WORD: &str = "GPSS";

/// Under way behind an autopilot of another maker, with the instruments on the whole screen.
pub(in crate::unit::tests) fn other_autopilot() -> Crew {
    let mut crew = aboard(|aircraft| aircraft.fitted.other_autopilot = true);
    crew.hold(Key::Back);
    crew
}

/// The autopilot is told to follow the plan, from the window of options, while the bug stands
/// to the left of the nose.
pub(in crate::unit::tests) fn gps_steering() -> Crew {
    let mut crew = other_autopilot();
    crew.turn(Knob::Left, true, -14);
    crew.open(Popup::PfdOptions);
    crew.tap(&Act::Send(Command::Select(Select::GpsSteering(true))));
    crew.pass(0.1);
    crew
}

/// The needle follows the first receiver.
pub(in crate::unit::tests) fn follow_receiver(crew: &mut Crew) {
    let receiver = NavCommand::Source(NavSource::Vloc(0));
    crew.flier.send(Command::Nav(receiver));
    crew.pass(0.1);
}

/// Where bugs of the heading are painted in the way of `shape`; that of the altitude stands
/// further to the right.
fn bugs(crew: &Crew, shape: &Shape) -> Vec<Point> {
    let painted = crew.painted();
    let bugs = painted
        .iter()
        .filter(|mark| mark.shape == *shape && mark.colour == Theme::CYAN && mark.at.len() == 7);
    let mut places: Vec<Point> = bugs.map(Mark::middle).collect();
    places.retain(|at| at.x < layout().altitude.x);
    places
}

fn word(crew: &Crew) -> Option<(Rgba8, Point)> {
    let words = crew.words(WORD);
    words.first().map(|word| (word.colour, word.middle()))
}

#[test]
fn a_button_turns_the_steering_on_and_the_bug_hollow() {
    let mut crew = other_autopilot();
    let filled = |crew: &Crew| (bugs(crew, &Shape::Filled).len(), word(crew));
    assert_eq!(filled(&crew), (1, None));
    crew = gps_steering();
    crew.key(Key::Back);
    assert_eq!(bugs(&crew, &Shape::Outline).len(), 1);
    // The bug beside the slip indicator is the one crossed out.
    let crossed = bugs(&crew, &Shape::Filled);
    let (ink, at) = word(&crew).unwrap();
    assert_eq!((ink, crossed.len()), (Theme::WHITE, 1));
    assert!((crossed[0].x - at.x).abs() < 1.0 && crossed[0].y > at.y);
    let place = Rect::centred(pt(at.x, at.y + 9.0), 30.0, 40.0);
    assert!(place.x > layout().airspeed.right());
    assert!(place.right() < layout().centre.x - 80.0);
    follow_receiver(&mut crew);
    assert_eq!(word(&crew).unwrap().0, Theme::YELLOW);
    crew.open(Popup::PfdOptions);
    crew.tap(&Act::Send(Command::Select(Select::GpsSteering(false))));
    crew.key(Key::Back);
    assert_eq!(filled(&crew), (1, None));
}

/// How often the crew is led to what flies the aircraft, from the instruments and in the
/// windows.
fn led_to_autopilot(crew: &mut Crew) -> [usize; 6] {
    let count = |crew: &Crew, popup: &Popup| {
        usize::from(
            crew.offers(|act| matches!(act, Act::Open(at) | Act::Instead(at) if at == popup)),
        )
    };
    let modes = Popup::ModeController;
    let on_instruments = count(crew, &modes);
    crew.open(Popup::MainMenu);
    let in_menu = count(crew, &modes);
    crew.unit.state.popups.clear();
    crew.open(Popup::SetupMenu);
    let [autopilot, director] = [Setup::Autopilot, Setup::Director].map(Popup::Setup);
    let in_setup = [count(crew, &autopilot), count(crew, &director)];
    crew.unit.state.popups.clear();
    crew.open(Popup::Setup(Setup::Pfd));
    crew.tap_on(|act| {
        matches!(act, Act::Open(Popup::Choices(choices)) if choices.title.ends_with("Knob Action")
            && choices.options.len() < 4 && choices.options.iter().any(|(name, _)| name.contains("Baro")))
    });
    let Some(Popup::Choices(knob)) = crew.unit.state.popups.pop() else {
        panic!("the knob has no actions");
    };
    let bug = knob
        .options
        .iter()
        .filter(|(name, _)| name.contains("FD"))
        .count();
    crew.unit.state.popups.clear();
    crew.open(Popup::PfdOptions);
    let steering = crew.lettered(WORD);
    [
        on_instruments,
        in_menu,
        in_setup[0],
        in_setup[1],
        bug,
        steering,
    ]
}

#[test]
fn the_crew_is_led_to_the_autopilot_that_is_fitted() {
    assert_eq!(led_to_autopilot(&mut other_autopilot()), [0, 0, 0, 0, 0, 1]);
    assert_eq!(led_to_autopilot(&mut Crew::aboard()), [1, 1, 1, 1, 1, 0]);
}
