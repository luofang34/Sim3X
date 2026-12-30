//! What the scales of the airspeed and of the vertical speed are marked with.

use sim_glass::{Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::Select;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::afcs::AfcsKey;

use super::super::painted::{Mark, Shape};
use super::{Crew, faulty, full, layout, layout_of, set_up};

fn ias(sensed: &mut Sensed, kt: f64) {
    if let Some(air) = &mut sensed.air {
        air.ias_kt = kt;
    }
}

/// The colour that lies highest at `at`.
fn seen(crew: &Crew, at: Point) -> Rgba8 {
    let mut marks = crew.painted();
    marks.retain(|mark| mark.shape == Shape::Filled && mark.covers(at) && mark.colour.a == 255);
    marks.last().unwrap().colour
}

/// Page 50, and for the Cessna its handbook: red below 40 knots, white for the flaps from 40
/// to 85, green from 48 to 129, yellow to 163 and a striped red and white from there on.
#[test]
fn each_range_of_the_airspeed_has_its_colour() {
    let look = |ias: fn(&mut Sensed), now: f32, kt: f32| {
        let crew = faulty(ias);
        let edge = layout().airspeed.right();
        // Four pixels are a knot; the white of the flaps gives its right half to the green.
        let y = layout().centre.y - (kt - now) * 4.0;
        [7.5, 2.5].map(|left| seen(&crew, pt(edge - left, y)))
    };
    let slow = |sensed: &mut Sensed| ias(sensed, 60.0);
    let fast = |sensed: &mut Sensed| ias(sensed, 145.0);
    for (kt, [left, right]) in [
        (38.0, [Theme::RED, Theme::RED]),
        (41.5, [Theme::WHITE, Theme::WHITE]),
        (46.5, [Theme::WHITE, Theme::WHITE]),
        (49.5, [Theme::WHITE, Theme::GREEN]),
        (83.5, [Theme::WHITE, Theme::GREEN]),
        (86.5, [Theme::GREEN, Theme::GREEN]),
    ] {
        assert_eq!(look(slow, 60.0, kt), [left, right], "{kt}");
    }
    for (kt, colour) in [
        (127.5, Theme::GREEN),
        (131.5, Theme::YELLOW),
        (161.5, Theme::YELLOW),
    ] {
        assert_eq!(look(fast, 145.0, kt), [colour; 2], "{kt}");
    }
    // Slanted white stripes over red begin at the speed never to exceed and go on upward.
    let crew = faulty(fast);
    let tape = layout().airspeed;
    let limit = layout().centre.y - (163.0 - 145.0) * 4.0;
    let strip = Rect::new(tape.right() - 10.0, tape.y, 10.0, limit - tape.y);
    let within = |colour| crew.painted_in(strip.inset(-0.5), colour);
    let red = within(Theme::RED);
    assert!(red.iter().any(|mark| {
        let foot = mark.at.iter().map(|at| at.y).fold(f32::MIN, f32::max);
        (foot - limit).abs() < 0.5 && mark.covers(strip.centre())
    }));
    let mut stripes = within(Theme::WHITE);
    stripes.retain(|mark| mark.shape == Shape::Filled && mark.at[0].y - mark.at[1].y > 5.0);
    assert!(stripes.len() as f32 >= strip.h / 16.0, "{}", stripes.len());
}

/// Page 52: the letters of the reference speeds stand right of the scale at their speeds.
#[test]
fn the_reference_speeds_stand_beside_the_scale_where_they_belong() {
    let crew = faulty(|sensed| ias(sensed, 80.0));
    let tape = layout().airspeed;
    let beside = Rect::new(tape.right(), tape.y, 30.0, tape.h);
    // The handbook: rotation 55, best angle 62, best glide 68, best rate 74, and manoeuvring
    // at full weight 105.
    for (letter, kt) in [
        ("R", 55.0),
        ("X", 62.0),
        ("G", 68.0),
        ("Y", 74.0),
        ("A", 105.0),
    ] {
        let mut words = crew.words(letter);
        words.retain(|word| beside.contains(word.at[0]));
        let [word] = &words[..] else {
            panic!("{letter}: {words:?}");
        };
        let at = layout().centre.y - (kt - 80.0) * 4.0;
        assert!((word.at[0].y - at).abs() < 1.0, "{letter}");
        assert_eq!(seen(&crew, word.at[0]), Theme::BLACK, "{letter}");
    }
}

/// Page 50: the true airspeed above the tape in white, the ground speed below it in magenta.
#[test]
fn the_true_airspeed_stands_above_the_tape_and_the_ground_speed_below() {
    let mut crew = full();
    // With the wind behind it the aircraft is faster over the ground.
    crew.flier.heading_true = 90.0;
    crew.flier.wind = [0.0, 25.0];
    crew.pass(0.5);
    let tape = layout().airspeed;
    let above = Rect::new(tape.x, tape.y - 30.0, tape.w, 30.0);
    let below = Rect::new(tape.x, tape.bottom(), tape.w, 30.0);
    let tas = crew.flier.tas_kt;
    for (area, name, kt, colour) in [
        (above, "TAS", tas, Theme::WHITE),
        (below, "GS", tas + 25.0, Theme::MAGENTA),
    ] {
        let marks = crew.painted();
        let words: Vec<_> = marks
            .iter()
            .filter_map(|mark| match &mark.shape {
                Shape::Word(word) if area.contains(mark.at[0]) => Some((word, mark.colour)),
                _ => None,
            })
            .collect();
        assert!(words.iter().any(|(word, _)| *word == name), "{words:?}");
        let figure = words
            .iter()
            .find_map(|(word, seen)| Some((word.parse::<f64>().ok()?, *seen)));
        let (shown, seen) = figure.unwrap();
        assert!((shown - kt).abs() < 2.0, "{name} {shown} for {kt}");
        assert_eq!(seen, colour, "{name}");
    }
}

/// The cyan bug on the scale in `area`, how far below the middle.
fn bug(crew: &Crew, area: Rect) -> f32 {
    let mut marks = crew.painted_in(area, Theme::CYAN);
    let whole = |mark: &Mark| {
        let high = mark.at.iter().map(|at| at.y);
        high.clone().fold(f32::MIN, f32::max) - high.fold(f32::MAX, f32::min) > 16.0
    };
    marks.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 7 && whole(mark));
    let [bug] = &marks[..] else {
        panic!("one bug: {marks:?}");
    };
    let at = bug.at.iter().map(|at| at.y);
    let middle = (at.clone().fold(f32::MIN, f32::max) + at.fold(f32::MAX, f32::min)) / 2.0;
    middle - layout().centre.y
}

/// Pages 309 to 312: the speed that is held has a cyan bug on its scale, and stands in green
/// in the box of the autopilot beside its mode, the vertical speed with an arrow for its
/// direction.
#[test]
fn what_the_director_holds_is_a_cyan_bug_on_its_scale_and_a_figure_in_the_box() {
    let mut crew = full();
    let send = |crew: &mut Crew, keys: &[AfcsKey]| {
        for key in keys {
            crew.flier.send(Command::Afcs(*key));
        }
        // The aircraft does not follow: its bug moves alone.
        crew.pass(0.1);
    };
    let area = layout().area;
    let band = Rect::new(area.centre().x, area.y, area.w / 2.0, 40.0);
    let boxed = |crew: &Crew| {
        let marks = crew.painted_in(band, Theme::GREEN);
        let words = marks.iter().filter_map(|mark| match &mark.shape {
            Shape::Word(word) => Some(word.clone()),
            _ => None,
        });
        words.collect::<Vec<_>>()
    };
    // Which way the arrow in the box points: its tip is the corner that stands alone.
    let arrow_up = |crew: &Crew| {
        let mut marks = crew.painted_in(band, Theme::GREEN);
        marks.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 3);
        let [arrow] = &marks[..] else {
            panic!("one arrow: {marks:?}");
        };
        let mut ys: Vec<f32> = arrow.at.iter().map(|at| at.y).collect();
        ys.sort_by(f32::total_cmp);
        ys[1] - ys[0] > ys[2] - ys[1]
    };
    crew.flier.send(Command::Select(Select::Altitude(9_000.0)));
    send(&mut crew, &[AfcsKey::Director, AfcsKey::Airspeed]);
    let start = crew.flier.suite.afcs.reference().unwrap().number();
    // The wheel makes the aircraft faster toward the pilot's feet.
    let speeds = Rect::new(
        layout().airspeed.x,
        layout().airspeed.y,
        layout().airspeed.w + 10.0,
        layout().airspeed.h,
    );
    crew.flier.send(Command::Afcs(AfcsKey::Wheel(-10)));
    crew.pass(0.1);
    let held = crew.flier.suite.afcs.reference().unwrap().number();
    assert!((held - start).abs() > 5.0);
    let now = crew.flier.suite.sensed.air.unwrap().ias_kt;
    let below = f64::from(bug(&crew, speeds));
    assert!((below - (now - held) * 4.0).abs() < 1.0, "{below}");
    assert!(boxed(&crew).contains(&format!("{held:.0}")));

    let climbs = Rect::new(
        layout().vertical.x - 1.0,
        layout().vertical.y,
        30.0,
        layout().vertical.h,
    );
    let half = |crew: &Crew| {
        let marks = crew.words(".5").into_iter().map(|word| word.at[0].y);
        marks.fold(f32::MIN, f32::max) - layout().centre.y
    };
    for (selected_ft, clicks, below, up) in [(9_000.0, 5, -1.0, true), (500.0, -5, 1.0, false)] {
        let mut crew = full();
        crew.flier
            .send(Command::Select(Select::Altitude(selected_ft)));
        send(&mut crew, &[AfcsKey::Director, AfcsKey::VerticalSpeed]);
        send(&mut crew, &[AfcsKey::Wheel(clicks)]);
        let fpm = crew.flier.suite.afcs.reference().unwrap().number();
        assert!((fpm.abs() - 500.0).abs() < 1.0, "{fpm}");
        assert!((bug(&crew, climbs) - below * half(&crew)).abs() < 1.0);
        assert!(
            boxed(&crew).contains(&"500".to_owned()),
            "{:?}",
            boxed(&crew)
        );
        assert_eq!(arrow_up(&crew), up);
    }
}

/// Section 7 of 190-02291-02: black on yellow, while the autopilot flies away from the limit.
#[test]
fn the_limits_of_the_speed_are_told_in_black_while_the_autopilot_keeps_to_them() {
    let words = |crew: &mut Crew, word: &str| {
        let mut seen = Vec::new();
        for _ in 0..12 {
            crew.pass(0.1);
            let words = crew.words(word);
            seen.extend(words.iter().map(|mark| mark.colour));
        }
        seen.dedup();
        seen
    };
    // Sixty knots, and ten below the speed never to exceed, 163.
    type Fault = fn(&mut Sensed);
    let cases: [(Fault, [bool; 2]); 4] = [
        (|sensed| ias(sensed, 59.0), [true, false]),
        (|sensed| ias(sensed, 90.0), [false, false]),
        (|sensed| ias(sensed, 152.0), [false, false]),
        (|sensed| ias(sensed, 154.0), [false, true]),
    ];
    for (fault, told) in cases {
        for engaged in [true, false] {
            let mut crew = full();
            let key = if engaged {
                AfcsKey::Autopilot
            } else {
                AfcsKey::Director
            };
            crew.flier.send(Command::Afcs(key));
            crew.flier.fault = fault;
            crew.pass(1.0);
            for (word, told) in ["MIN SPEED", "MAX SPEED"].into_iter().zip(told) {
                let wanted: &[_] = if told && engaged {
                    &[Theme::BLACK]
                } else {
                    &[]
                };
                assert_eq!(words(&mut crew, word), wanted, "{word} {told} {engaged}");
            }
        }
    }
}

/// Section 7 of 190-02291-02 has the words above the airspeed tape, and figure 10-8 of
/// 190-01754-00 as wide as it, beneath the box of the true airspeed. Beside the round gauge,
/// for which no document shows them, they stand beneath the same box.
#[test]
fn the_limits_of_the_speed_stand_on_yellow_at_the_head_of_the_tape() {
    let mut rounded = full();
    set_up(&mut rounded, |pfd| pfd.round_gauges = true);
    let split = Crew::aboard();
    let beside = layout_of(&split, true).airspeed;
    let head = |tape: Rect| pt(tape.x, tape.y);
    let round = pt(layout().centre.x - 525.0, layout().centre.y - 142.0);
    for (mut crew, at) in [
        (full(), head(layout().airspeed)),
        (split, head(beside)),
        (rounded, round),
    ] {
        crew.flier.send(Command::Afcs(AfcsKey::Autopilot));
        crew.flier.fault = |sensed| ias(sensed, 59.0);
        crew.pass(1.0);
        let told = (0..10).any(|_| {
            crew.pass(0.1);
            !crew.words("MIN SPEED").is_empty()
        });
        assert!(told, "at {at:?}");
        let near = |a: Point, b: Point| (a.x - b.x).abs() < 0.1 && (a.y - b.y).abs() < 0.1;
        let plate = Rect::new(at.x, at.y, 98.0, 22.0);
        let word = crew.words("MIN SPEED")[0].middle();
        assert!(near(word, plate.centre()), "{word:?} on {plate:?}");
        let yellow = crew.painted_in(plate.inset(-1.0), Theme::YELLOW);
        assert!(yellow.iter().any(|mark| {
            let whole = mark.shape == Shape::Filled && mark.at.len() == 4;
            let end = pt(plate.right(), plate.bottom());
            whole && near(mark.at[0], at) && near(mark.at[2], end)
        }));
    }
}
