//! The round gauges, as the picture the maker shows of them has them. A pixel of it is four
//! of the display, which is how near the places are known.

use sim_glass::{Point, Rect, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::Select;

use super::super::album::instruments::approaching;
use super::super::painted::{Mark, Shape};
use super::{Crew, full, layout, set_up};
use crate::unit::style::{FACE, PLATE};

/// How far a place may be from where the picture has it, pixels.
const NEAR_PX: f32 = 3.0;

/// How far the gauges stand beside the aircraft symbol and the compass.
const ASIDE: f32 = 387.0;

fn rounded() -> Crew {
    let mut crew = full();
    set_up(&mut crew, |pfd| pfd.round_gauges = true);
    crew
}

/// The centres of airspeed, altimeter, turn rate and vertical speed.
fn centres() -> [Point; 4] {
    let (upper, lower) = (layout().centre, layout().compass);
    [
        pt(upper.x - ASIDE, upper.y),
        pt(upper.x + ASIDE, upper.y),
        pt(lower.x - ASIDE, lower.y),
        pt(lower.x + ASIDE, lower.y),
    ]
}

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() <= NEAR_PX
}

fn around(centre: Point) -> Rect {
    Rect::centred(centre, 270.0, 270.0)
}

/// Where the pointer of the gauge at `centre` shows to, degrees clockwise from up.
fn shown_deg(crew: &Crew, centre: Point) -> f32 {
    let marks = crew.painted_in(around(centre), Theme::WHITE).into_iter();
    let mut hands = marks.filter(|mark| {
        let far = |at: &Point| (at.x - centre.x).hypot(at.y - centre.y);
        mark.shape == Shape::Filled
            && mark.at.len() == 4
            && mark.at.iter().map(far).fold(0.0, f32::max) > 100.0
            && mark.at.iter().map(far).fold(f32::MAX, f32::min) < 7.0
    });
    let hand: Mark = hands.next().unwrap();
    assert_eq!(hands.next(), None, "one pointer");
    let middle = hand.middle();
    let deg = (middle.x - centre.x)
        .atan2(centre.y - middle.y)
        .to_degrees();
    deg.rem_euclid(360.0)
}

#[test]
fn the_gauges_and_their_plates_stand_as_in_the_picture() {
    let crew = rounded();
    let discs = crew.painted_in(layout().area, FACE);
    for (centre, radius) in centres().into_iter().zip([133.0, 133.0, 123.0, 123.0]) {
        let at = |mark: &&Mark| near(mark.at[0].x, centre.x) && near(mark.at[0].y, centre.y);
        let Some(Shape::Disc(found)) = discs.iter().find(at).map(|disc| &disc.shape) else {
            panic!("{discs:?}");
        };
        assert!(near(*found, radius), "{found} for {radius}");
    }
    let [airspeed, ..] = centres();
    let plates = crew.painted_in(Rect::centred(airspeed, 290.0, 360.0), PLATE);
    let tops: Vec<_> = [-170.6, 145.0]
        .into_iter()
        .filter(|top| {
            let corner = |at: &Point| [at.x - airspeed.x, at.y - airspeed.y];
            plates.iter().any(|plate| {
                let corners: Vec<_> = plate.at.iter().map(corner).collect();
                let least = |axis: usize| corners.iter().map(|at| at[axis]).fold(1e9, f32::min);
                near(least(0), -137.5) && near(least(1), *top)
            })
        })
        .collect();
    assert_eq!(tops.len(), 2, "true airspeed and ground speed: {plates:?}");
}

#[test]
fn the_gauges_are_named_as_in_the_picture() {
    let crew = rounded();
    let [airspeed, altitude, turn, climb] = centres();
    for (centre, name, down) in [
        (airspeed, "KT", -57.7),
        (airspeed, "AIRSPEED", -33.0),
        (altitude, "100 FEET", -57.7),
        (altitude, "ALTITUDE", -33.0),
        (turn, "TURN RATE", -53.0),
        (turn, "NO PITCH", 38.0),
        (turn, "INFORMATION", 52.0),
        (turn, "2 MIN", 112.6),
        (climb, "1000 FPM", -55.3),
        (climb, "VERTICAL", -31.9),
        (climb, "SPEED", 31.0),
    ] {
        let words = crew.words(name);
        let at = words
            .iter()
            .map(|word| word.middle())
            .find(|at| (at.y - centre.y - down).abs() < 1.0)
            .unwrap_or_else(|| panic!("{name}"));
        let far = [at.x - centre.x, at.y - centre.y];
        // After the sign of the times a word is placed by where it begins.
        let aside = if name.starts_with('1') { -24.0 } else { 0.0 };
        assert!(near(far[0], aside) && near(far[1], down), "{name}: {far:?}");
    }
    assert_eq!(crew.words("×").len(), 2);
}

#[test]
fn the_pointers_show_what_the_scales_of_the_picture_have_there() {
    let [airspeed, altitude, _, climb] = centres();
    let mut crew = rounded();
    // Slower than the scale begins, the pointer rests before its first mark.
    for (kt, deg) in [(100.0, 160.0), (40.0, 40.0), (160.0, 280.0), (0.0, 6.0)] {
        let air = crew.flier.suite.sensed.air.as_mut().unwrap();
        air.ias_kt = kt;
        crew.look();
        let shown = shown_deg(&crew, airspeed);
        assert!((shown - deg).abs() < 0.5, "{kt} kt: {shown}");
    }
    for (ft, deg) in [(3_000.0, 0.0), (3_250.0, 90.0), (12_900.0, 324.0)] {
        crew.flier.suite.flight.altitude_ft = Some(ft);
        crew.look();
        let shown = shown_deg(&crew, altitude);
        assert!((shown - deg).abs() < 0.5, "{ft} ft: {shown}");
    }
    for (fpm, deg) in [
        (0.0, 270.0),
        (500.0, 315.0),
        (1_000.0, 0.0),
        (1_500.0, 36.0),
        (-1_000.0, 180.0),
        (-2_000.0, 108.0),
        (-4_000.0, 108.0),
    ] {
        let air = crew.flier.suite.sensed.air.as_mut().unwrap();
        air.vs_fpm = fpm;
        crew.look();
        let shown = shown_deg(&crew, climb);
        let apart = (shown - deg + 180.0).rem_euclid(360.0) - 180.0;
        assert!(apart.abs() < 0.5, "{fpm} fpm: {shown}");
    }
}

/// The aeroplane of the turn rate shows one that turns at three degrees a second with its
/// wing at the lower long mark.
#[test]
fn the_wing_is_at_its_mark_at_the_standard_rate() {
    let [_, _, turn, _] = centres();
    let mut crew = rounded();
    for (rate, deg) in [(0.0, 0.0), (3.0, 30.0), (-3.0, -30.0), (1.5, 15.0)] {
        let attitude = crew.flier.suite.sensed.attitude.as_mut().unwrap();
        attitude.turn_rate_dps = rate;
        crew.look();
        let marks = crew.painted_in(around(turn), Theme::WHITE);
        let wings = marks.iter().find(|mark| mark.at.len() > 12).unwrap();
        let ends = wings.at.iter().copied();
        let far = |at: &Point| (at.x - turn.x).hypot(at.y - turn.y);
        let right = ends
            .filter(|at| at.x > turn.x)
            .max_by(|a, b| far(a).total_cmp(&far(b)));
        let right = right.unwrap();
        let shown = (right.y - turn.y).atan2(right.x - turn.x).to_degrees();
        assert!((shown - deg).abs() < 3.0, "{rate}: {shown}");
    }
}

/// The scale of the vertical speed says it all: a figure beside it would be a signed nothing
/// whenever the aircraft sinks a little.
#[test]
fn the_vertical_speed_has_no_figure_of_its_own() {
    let [_, _, _, climb] = centres();
    let mut crew = rounded();
    let mut words = Vec::new();
    for fpm in [0.0, -20.0, 730.0] {
        crew.flier.suite.sensed.air.as_mut().unwrap().vs_fpm = fpm;
        crew.look();
        let marks = crew.painted_in(around(climb), Theme::WHITE).into_iter();
        let now = marks.filter_map(|mark| match mark.shape {
            Shape::Word(word) => Some(word),
            _ => None,
        });
        words.push(now.collect::<Vec<_>>());
    }
    assert!(words[0].iter().any(|word| word == "UP"), "{words:?}");
    assert!(words.iter().all(|now| *now == words[0]), "{words:?}");
}

/// What guides a descent is as needed beside the round altimeter as beside the tape.
#[test]
fn a_glidepath_and_the_minimums_are_shown_with_round_gauges_too() {
    let mut crew = approaching("R09", 4.0, 0.0, 1_500.0);
    let [_, altitude, ..] = centres();
    let beside = Rect::new(altitude.x - 170.0, altitude.y - 125.0, 32.0, 230.0);
    let painted = |crew: &Crew| crew.painted_in(beside, Theme::MAGENTA).len();
    set_up(&mut crew, |pfd| pfd.round_gauges = true);
    assert!(crew.flier.suite.nav.vdi.is_some(), "a glidepath is there");
    assert!(painted(&crew) >= 2, "its letter and its mark");
    let at_rim = |crew: &Crew| {
        let marks = crew.painted_in(around(altitude), Theme::CYAN).into_iter();
        marks.filter(|mark| mark.at.len() == 10).count()
    };
    assert_eq!(at_rim(&crew), 0);
    let now = crew.flier.suite.flight.altitude_ft.unwrap();
    crew.flier
        .send(Command::Select(Select::Minimums(Some(now - 300.0))));
    crew.pass(0.2);
    assert_eq!(at_rim(&crew), 1);
}
