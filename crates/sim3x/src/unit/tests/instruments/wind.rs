//! The window of the wind left of the compass.

use sim_glass::{Rect, Theme};

use sim3x_avionics::demo::Flier;

use super::super::painted::{Mark, Shape};
use super::{Crew, full, layout};
use crate::unit::act::{Popup, Setup};

/// Where the window stands: to the upper left of the compass.
fn window() -> Rect {
    let compass = layout().compass;
    Rect::new(compass.x - 249.0, compass.y - 131.5, 92.0, 51.0)
}

fn within(crew: &Crew) -> Vec<Mark> {
    let mut marks = crew.painted_in(window(), Theme::WHITE);
    marks.retain(|mark| mark.at.iter().all(|at| window().contains(*at)));
    marks
}

fn words(crew: &Crew) -> Vec<String> {
    let words = within(crew)
        .into_iter()
        .filter_map(|mark| match mark.shape {
            Shape::Word(word) => Some(word),
            _ => None,
        });
    words.collect()
}

/// Chosen by its name in the window of the setup.
fn choose(crew: &mut Crew, name: &str) {
    crew.open(Popup::Setup(Setup::Pfd));
    crew.set("Wind Vector", name);
    crew.unit.state.popups.clear();
    crew.pass(0.1);
}

/// Pages 22 and 78: the speed and the direction with one arrow that points where the wind
/// goes, as seen from the aircraft; words when it is not known; and nothing at all.
#[test]
fn the_wind_has_its_speed_and_direction_and_an_arrow_that_goes_with_it() {
    let mut crew = full();
    crew.flier = Flier::at(270.0, 20.0, 90.0);
    // It blows from 120 degrees by the map, 131 by the compass, to 300.
    let from = 120.0_f64.to_radians();
    crew.flier.wind = [-20.0 * from.cos(), -20.0 * from.sin()];
    crew.pass(40.0);
    choose(&mut crew, "Speed/Dir");
    let told = words(&crew);
    let number = |word: &String| word.trim_end_matches('°').parse::<f64>().ok();
    let numbers: Vec<f64> = told.iter().filter_map(number).collect();
    let [speed, direction] = numbers[..] else {
        panic!("{told:?}");
    };
    assert!((speed - 20.0).abs() < 1.1, "{speed}");
    assert!((direction - 131.0).abs() < 2.1, "{direction}");
    assert!(told.contains(&"KT".to_owned()), "{told:?}");
    let mut heads = within(&crew);
    heads.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 4);
    let [head] = &heads[..] else {
        panic!("one arrow: {heads:?}");
    };
    // The third corner of a head is where it sits on its line.
    let (tip, neck) = (head.at[0], head.at[2]);
    let toward = (tip.x - neck.x).atan2(neck.y - tip.y).to_degrees();
    let seen = 300.0 - crew.flier.heading_true as f32;
    let off = (toward - seen + 540.0).rem_euclid(360.0) - 180.0;
    assert!(off.abs() < 3.0, "{toward} for {seen}");

    choose(&mut crew, "Off");
    assert!(within(&crew).is_empty());

    choose(&mut crew, "Speed/Dir");
    crew.flier.fault = |sensed| sensed.gps = None;
    crew.pass(1.0);
    assert_eq!(words(&crew).join(" ").to_uppercase(), "NO WIND DATA");
}
