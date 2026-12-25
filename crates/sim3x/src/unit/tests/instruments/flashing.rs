//! What flashes until the crew has seen it, and what only for a time.

use std::time::Duration;

use sim_glass::{Rect, Rgba8, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::{AlertCommand, Select};
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::flight::INCIDENCE;

use super::super::painted::Shape;
use super::{Crew, faulty, full, layout};
use crate::unit::Key;
use crate::unit::act::{Act, Popup};

/// Whether `seen` holds in each of the eighths of a second of the next two seconds, with
/// the aircraft standing still in the air.
fn blinks(crew: &mut Crew, seen: impl Fn(&Crew) -> bool) -> Vec<bool> {
    let looks = (0..16_u8).map(|_| {
        crew.now += Duration::from_millis(125);
        crew.look();
        seen(crew)
    });
    looks.collect()
}

/// It comes and goes, about as long there as away.
fn flashes(looks: &[bool]) -> bool {
    let lit = looks.iter().filter(|lit| **lit).count();
    let changes = looks.windows(2).filter(|pair| pair[0] != pair[1]).count();
    (6..=10).contains(&lit) && changes >= 4
}

fn hot_oil(sensed: &mut Sensed) {
    sensed.engine.oil_f = Some(249.0);
}

fn warned() -> Crew {
    let crew = faulty(hot_oil);
    let alerts = &crew.flier.suite.alerts.crew;
    assert!(alerts.iter().any(|alert| alert.text == "OIL TEMP"));
    crew
}

fn oil(crew: &Crew) -> bool {
    crew.reads("OIL TEMP", Theme::RED)
}

#[test]
fn a_warning_flashes_in_red_letters_until_its_window_is_touched() {
    let mut crew = warned();
    assert!(flashes(&blinks(&mut crew, oil)));
    // No red plate behind it: its letters are what is red.
    let window = Rect::centred(
        pt(layout().compass.x + 210.0, layout().compass.y),
        120.0,
        200.0,
    );
    let plates = |crew: &Crew| {
        let marks = crew.painted_in(window, Theme::RED);
        marks.iter().filter(|mark| mark.at.len() > 1).count()
    };
    assert_eq!(plates(&crew), 0);
    crew.tap(&Act::Send(Command::Alert(AlertCommand::Acknowledge)));
    assert!(blinks(&mut crew, oil).iter().all(|lit| *lit));
}

#[test]
fn a_warning_is_acknowledged_with_the_back_key_too() {
    let mut crew = warned();
    let split = crew.unit.state.split;
    crew.key(Key::Back);
    assert!(blinks(&mut crew, oil).iter().all(|lit| *lit));
    assert_eq!(crew.unit.state.split, split, "it does nothing else");
    let alerts = &crew.flier.suite.alerts.crew;
    assert!(alerts.iter().all(|alert| alert.acknowledged));
}

#[test]
fn a_new_caution_does_not_keep_the_back_key_from_its_work() {
    let mut crew = faulty(|sensed| sensed.engine.fuel_left_gal = Some(3.0));
    crew.open(Popup::Timer);
    crew.key(Key::Back);
    assert_eq!(crew.top(), None);
    let alerts = &crew.flier.suite.alerts.crew;
    assert!(!alerts.is_empty() && alerts.iter().all(|alert| alert.acknowledged));
}

#[test]
fn a_caution_does_not_flash() {
    let mut crew = faulty(|sensed| sensed.engine.fuel_left_gal = Some(3.0));
    let low = |crew: &Crew| crew.reads("L FUEL LOW", Theme::YELLOW);
    assert!(blinks(&mut crew, low).iter().all(|lit| *lit));
}

#[test]
fn the_red_part_of_the_incidence_gauge_flashes_at_the_stall_and_not_before() {
    let gauge = |crew: &Crew| {
        let at = pt(layout().centre.x - 81.0, layout().centre.y - 25.0);
        !crew
            .painted_in(Rect::centred(at, 38.0, 97.0), Theme::RED)
            .is_empty()
    };
    let at = |aoa: fn(&mut Sensed)| {
        let mut crew = faulty(aoa);
        blinks(&mut crew, gauge)
    };
    let near = at(|sensed| sensed.air.as_mut().unwrap().aoa = Some(INCIDENCE.stall - 0.01));
    assert!(near.iter().all(|lit| *lit), "red, not yet at the stall");
    let stalled = at(|sensed| sensed.air.as_mut().unwrap().aoa = Some(INCIDENCE.stall));
    assert!(flashes(&stalled), "{stalled:?}");
}

/// The selected altitude in its window above the tape.
fn selected(crew: &Crew, colour: Rgba8) -> bool {
    let tape = layout().altitude;
    let window = Rect::new(tape.x, tape.y - 28.0, tape.w, 28.0);
    let words = crew.painted_in(window, colour);
    words
        .iter()
        .any(|mark| mark.shape == Shape::Word("8".to_owned()))
}

#[test]
fn the_selected_altitude_flashes_as_it_is_approached_and_in_yellow_as_it_is_left() {
    let mut crew = full();
    crew.flier.altitude_ft = 5_000.0;
    crew.flier.send(Command::Select(Select::Altitude(8_000.0)));
    crew.pass(0.3);
    let cyan = |crew: &Crew| selected(crew, Theme::CYAN);
    assert!(blinks(&mut crew, cyan).iter().all(|lit| *lit));
    for altitude_ft in [7_100.0, 7_850.0] {
        crew.flier.altitude_ft = altitude_ft;
        crew.pass(0.3);
        assert!(flashes(&blinks(&mut crew, cyan)), "{altitude_ft}");
        crew.pass(5.0);
        assert!(blinks(&mut crew, cyan).iter().all(|lit| *lit));
    }
    crew.flier.altitude_ft = 8_000.0;
    crew.pass(0.3);
    crew.flier.altitude_ft = 8_300.0;
    crew.pass(0.3);
    let yellow = |crew: &Crew| selected(crew, Theme::YELLOW);
    assert!(flashes(&blinks(&mut crew, yellow)));
    crew.pass(5.0);
    assert!(blinks(&mut crew, yellow).iter().all(|lit| *lit));
}

/// The plate of the selected altitude: the colour of each surface it is made of, from its
/// top to its foot.
fn plate(crew: &Crew) -> Vec<Rgba8> {
    let tape = layout().altitude;
    let window = Rect::new(tape.x - 1.0, tape.y - 31.0, tape.w + 2.0, 32.0);
    let mut marks = crew.painted();
    marks.retain(|mark| {
        let within = mark.at.iter().all(|corner| window.contains(*corner));
        mark.shape == Shape::Filled && within && mark.at.len() == 4
    });
    marks.iter().map(|mark| mark.colour).collect()
}

/// The figure of the guide has the same plate under either colour.
#[test]
fn an_altitude_that_was_left_is_yellow_on_the_plate_it_had() {
    let mut crew = full();
    crew.flier.altitude_ft = 8_000.0;
    crew.flier.send(Command::Select(Select::Altitude(8_000.0)));
    crew.pass(6.0);
    assert!(selected(&crew, Theme::CYAN) && !selected(&crew, Theme::YELLOW));
    let held = plate(&crew);
    crew.flier.altitude_ft = 8_300.0;
    crew.pass(0.3);
    crew.pass(6.0);
    assert!(selected(&crew, Theme::YELLOW) && !selected(&crew, Theme::CYAN));
    assert_eq!(plate(&crew), held);
    // Page 343: half of the light behind it shows through at its top, and nearly none at its
    // foot.
    assert!(held.windows(2).all(|pair| pair[0].a < pair[1].a));
    let foot = held.last().unwrap().a;
    assert!(
        (115..=135).contains(&held[0].a) && (220..=240).contains(&foot),
        "{held:?}"
    );
}

/// Page 96: an advisory is told in white, and stands still as a caution does.
#[test]
fn an_advisory_is_white_and_does_not_flash() {
    let mut crew = warned();
    // No alert of the avionics has this level: what is asked is how the display letters one.
    for alert in &mut crew.flier.suite.alerts.crew {
        alert.level = AlertLevel::Advisory;
    }
    let white = |crew: &Crew| crew.reads("OIL TEMP", Theme::WHITE);
    assert!(blinks(&mut crew, white).iter().all(|lit| *lit));
}
