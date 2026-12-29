//! The attitude indicator as it stands on the sky and the ground.

use sim_glass::{FaceId, Faces, Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::suite::afcs::AfcsKey;

use super::super::ink::Ink;
use super::super::painted::{Mark, Shape};
use super::{Crew, full, hold_attitude, layout, layout_of, set_up};
use crate::unit::act::Act;

/// The attitudes that show the five and the ten above the horizon and below it.
const PITCHES: [f64; 2] = [7.5, -7.5];

/// An attitude over the terrain or over plain blue and brown.
fn held(terrain: bool, roll: f64, pitch: f64) -> Crew {
    let mut crew = full().over_ground();
    set_up(&mut crew, |pfd| pfd.synthetic_vision = terrain);
    hold_attitude(&mut crew, roll, pitch);
    crew
}

/// Pages 52 and 53, whose figures are a pixel of the display to a pixel, on the full screen.
#[test]
fn the_numbers_of_the_scale_stand_as_far_out_as_in_the_figures() {
    for (terrain, number, out) in [(true, "5", 41.0), (false, "10", 72.5)] {
        let crew = held(terrain, 0.0, 0.0);
        let centre = layout().centre;
        let ink = Ink::of(crew.frame());
        let faces = Faces::load().unwrap();
        let scale = Rect::centred(centre, 200.0, 150.0);
        let numbers = ink
            .words_in(scale)
            .filter(|word| word.text == number && word.colour.r == 255);
        let far = numbers.map(|word| {
            let wide = faces.width(FaceId::FlightBold, word.size, number);
            word.at.x + wide.unwrap() / 2.0 - centre.x
        });
        let far: Vec<f32> = far.collect();
        // One at each side of the line above the horizon and of the one below it.
        assert_eq!(far.iter().filter(|far| **far > 0.0).count(), 2, "{far:?}");
        assert!(
            far.len() == 4 && far.iter().all(|far| (far.abs() - out).abs() < 0.3),
            "{far:?}"
        );
    }
}

/// The lines of the pitch scale with the wings level, each with its corners from left to right.
fn lines(crew: &Crew) -> Vec<Mark> {
    let centre = layout().centre;
    let mut painted = crew.painted();
    painted.retain(|mark| {
        let white = Rgba8 {
            a: 255,
            ..mark.colour
        } == Theme::WHITE;
        let widest = mark.at.iter().map(|at| (at.x - centre.x).abs());
        let widest = widest.fold(0.0, f32::max);
        let near = mark.at.iter().all(|at| (at.y - centre.y).abs() < 112.0);
        mark.shape == Shape::Stroke
            && white
            && near
            && (10.0..40.0).contains(&widest)
            && (mark.middle().x - centre.x).abs() < 0.1
    });
    painted
}

/// How far below the aircraft symbol a mark lies: its first corner that is no bent end.
fn below(mark: &Mark) -> f32 {
    mark.at[mark.at.len() / 2].y - layout().centre.y
}

#[test]
fn each_number_on_the_sky_and_on_the_ground_stands_on_its_dark_edge() {
    for (terrain, pitch) in PITCHES.into_iter().flat_map(|p| [(true, p), (false, p)]) {
        let painted = held(terrain, 0.0, pitch).painted();
        let ten = |mark: &Mark| {
            mark.shape == Shape::Word("10".to_owned())
                && Rgba8 {
                    a: 255,
                    ..mark.colour
                } == Theme::WHITE
                && Rect::centred(layout().centre, 200.0, 220.0).contains(mark.middle())
        };
        let tens: Vec<_> = (0..painted.len()).filter(|i| ten(&painted[*i])).collect();
        assert_eq!(tens.len(), 2, "{terrain} {pitch}");
        for at in tens {
            // Each digit has its own edge, painted right before the number.
            let [one, nought] = [&painted[at - 2], &painted[at - 1]];
            assert_eq!(one.shape, Shape::Word("1".to_owned()));
            assert_eq!(nought.shape, Shape::Word("0".to_owned()));
            for edge in [one, nought] {
                assert_eq!(
                    edge.colour,
                    Theme::with_alpha(Theme::BLACK, painted[at].colour.a)
                );
            }
            let left = painted[at].middle().x;
            assert!(left < one.middle().x && one.middle().x < nought.middle().x);
        }
    }
}

#[test]
fn the_words_on_the_sky_have_an_edge() {
    let mut crew = full();
    crew.flier.fault = |sensed| sensed.attitude = None;
    crew.pass(0.5);
    let word = crew.words("ATTITUDE FAIL")[0].middle();
    let edge = |at: Point| (at.y - word.y).abs() < 0.1;
    let black = crew
        .words("F")
        .into_iter()
        .filter(|mark| edge(mark.middle()));
    assert!(black.into_iter().all(|mark| mark.colour == Theme::BLACK));
    assert!(crew.words("F").iter().any(|mark| edge(mark.middle())));
}

#[test]
fn the_line_of_each_ten_degrees_is_bent_toward_the_horizon() {
    for (terrain, pitch) in PITCHES.into_iter().flat_map(|p| [(true, p), (false, p)]) {
        let lines = lines(&held(terrain, 0.0, pitch));
        let bent: Vec<_> = lines.iter().filter(|line| line.at.len() == 4).collect();
        // The closer plain scale shows the line of twenty as well.
        let count = if terrain { 1 } else { 2 };
        assert_eq!(bent.len(), count, "{terrain} {pitch}");
        for line in bent {
            let toward = line.at[0].y - line.at[1].y;
            // Nose up the horizon is below.
            assert!(
                f64::from(toward) * pitch > 0.0,
                "{terrain} {pitch}: {toward}"
            );
        }
        assert!(lines.iter().all(|line| [2, 4].contains(&line.at.len())));
    }
}

#[test]
fn the_pitch_scale_fades_toward_the_roll_scale_and_the_ball() {
    let mut seen = Vec::new();
    for step in 0..60_u8 {
        let crew = held(true, 0.0, f64::from(step) / 10.0);
        seen.extend(lines(&crew).iter().map(|line| (below(line), line.colour.a)));
    }
    let faint = |from: f32, to: f32| {
        let within = seen.iter().filter(|(below, _)| (from..to).contains(below));
        within.map(|(_, alpha)| *alpha).collect::<Vec<_>>()
    };
    assert!(faint(-91.0, 65.0).iter().all(|alpha| *alpha == 255));
    for (from, to) in [(-109.0, -93.0), (67.0, 85.0)] {
        let faint = faint(from, to);
        assert!(!faint.is_empty() && faint.iter().all(|alpha| (1..255).contains(alpha)));
    }
    assert!(faint(-200.0, -110.5).is_empty() && faint(86.5, 200.0).is_empty());
}

#[test]
fn the_aircraft_symbol_is_lit_from_above() {
    // The figures of pages 48, 52 and 53 have the bars at these places from the middle.
    for (wide, bars) in [(true, [128.0, 164.5]), (false, [110.5, 139.0])] {
        let mut crew = held(false, 0.0, 0.0);
        if !wide {
            crew.tap(&Act::ToggleSplit);
        }
        let centre = layout_of(&crew, !wide).centre;
        let filled = |across: f32, down: f32| {
            let place = pt(centre.x + across, centre.y + down);
            let mut painted = crew.painted();
            painted.retain(|mark| mark.shape == Shape::Filled && mark.covers(place));
            painted.pop().unwrap().colour
        };
        for side in [-1.0, 1.0] {
            for within in [bars[0] + 4.0, bars[1] - 1.0] {
                assert_eq!(filled(side * within, -2.5), Theme::YELLOW);
                let shaded = filled(side * within, 2.5);
                assert!(shaded != Theme::YELLOW && shaded.r > shaded.b && shaded.g > shaded.b);
                assert_eq!(filled(side * 52.0, 29.0), shaded);
            }
            assert_eq!(filled(side * 80.0, 29.0), Theme::YELLOW);
            for beyond in [bars[0] - 1.0, bars[1] + 1.0] {
                assert_ne!(
                    filled(side * beyond, -2.5),
                    Theme::YELLOW,
                    "{wide} {beyond}"
                );
            }
        }
    }
}

#[test]
fn the_plain_scale_is_closer_and_numbers_each_ten() {
    let spacing = |crew: &Crew| {
        let mut places: Vec<f32> = lines(crew).iter().map(below).collect();
        places.sort_by(f32::total_cmp);
        let apart = places.windows(2).map(|pair| pair[1] - pair[0]);
        apart.fold(f32::MAX, f32::min)
    };
    let (plain, over) = (held(false, 0.0, 7.5), held(true, 0.0, 7.5));
    assert!(
        (spacing(&plain) - 2.5 * 6.38).abs() < 0.1,
        "{}",
        spacing(&plain)
    );
    assert!(
        (spacing(&over) - 2.5 * 14.3).abs() < 0.1,
        "{}",
        spacing(&over)
    );
    let near = |crew: &Crew, number: &str| {
        let scale = Rect::centred(layout().centre, 200.0, 220.0);
        let mut words = crew.words(number);
        words.retain(|word| scale.contains(word.middle()) && word.colour == Theme::WHITE);
        words.len()
    };
    assert_eq!([near(&over, "5"), near(&over, "10")], [2, 2]);
    assert_eq!(
        [near(&plain, "5"), near(&plain, "10"), near(&plain, "20")],
        [0, 2, 2]
    );
}

#[test]
fn the_bars_of_the_director_lie_at_their_pitch_on_either_scale() {
    for terrain in [true, false] {
        let mut crew = held(terrain, 0.0, 2.0);
        crew.flier.send(Command::Afcs(AfcsKey::Director));
        crew.pass(0.2);
        // The hands leave the pitch the director holds.
        hold_attitude(&mut crew, 0.0, 5.0);
        let asked = crew
            .flier
            .suite
            .afcs
            .director()
            .and_then(|on| on.commands)
            .unwrap()
            .pitch_deg;
        let pitch = crew.flier.suite.sensed.attitude.unwrap().pitch_deg;
        let mut bars =
            crew.painted_in(Rect::centred(layout().centre, 220.0, 230.0), Theme::MAGENTA);
        bars.retain(|mark| mark.at.len() == 4);
        let apex = bars[0].at[0].y - layout().centre.y;
        let scale = if terrain { 14.3 } else { 6.38 };
        let wanted = (pitch - asked) as f32 * scale;
        assert!((asked - pitch).abs() > 0.5, "the bars are off the symbol");
        assert!((apex - wanted).abs() < 0.3, "{terrain}: {apex} {wanted}");
        crew.flier.send(Command::Afcs(AfcsKey::Director));
        crew.pass(0.2);
        assert!(cues(&crew).is_empty(), "the bars go with the director");
    }
}

/// Everything magenta near the middle of the attitude.
fn cues(crew: &Crew) -> Vec<Mark> {
    crew.painted_in(Rect::centred(layout().centre, 220.0, 230.0), Theme::MAGENTA)
}

/// One bar for the bank and one for the pitch, that cross each other.
#[test]
fn the_dual_cue_has_an_upright_and_a_level_bar_in_place_of_the_single_cue() {
    for (roll, pitch) in [(-10.0, 4.0), (10.0, -4.0)] {
        let mut crew = held(true, 0.0, 0.0);
        set_up(&mut crew, |pfd| pfd.dual_cue = true);
        crew.flier.send(Command::Afcs(AfcsKey::Director));
        crew.pass(0.2);
        // The hands leave the wings level and the pitch that the director holds.
        hold_attitude(&mut crew, roll, pitch);
        let cues = cues(&crew);
        assert_eq!(cues.len(), 2, "{cues:?}");
        let long = |mark: &Mark| {
            let [from, to] = mark.at.as_slice() else {
                panic!("no line: {mark:?}");
            };
            assert_eq!(mark.shape, Shape::Stroke);
            [(to.x - from.x).abs(), (to.y - from.y).abs()]
        };
        let upright = cues.iter().find(|mark| long(mark)[0] < 0.1).unwrap();
        let level = cues.iter().find(|mark| long(mark)[1] < 0.1).unwrap();
        assert!(long(upright)[1] > 100.0 && long(level)[0] > 100.0);
        // To the side to roll to, and to where the nose is to go.
        let (right, down) = (upright.middle().x, level.middle().y);
        let centre = layout().centre;
        assert!(f64::from(right - centre.x) * roll < -30.0, "{right}");
        assert!(f64::from(down - centre.y) * pitch > 30.0, "{down}");
        crew.flier.fault = |sensed| sensed.attitude = None;
        crew.pass(0.2);
        assert!(self::cues(&crew).is_empty());
    }
}

#[test]
fn red_chevrons_follow_each_other_to_straight_down() {
    for pitch in [-35.0, -60.0, -80.0] {
        let crew = held(false, 0.0, pitch);
        let round = Rect::centred(layout().centre, 60.0, 170.0);
        let mut legs = crew.painted_in(round, Theme::RED);
        legs.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 5);
        let tall = |leg: &Mark| {
            let down = leg.at.iter().map(|at| at.y);
            [
                down.clone().fold(f32::MAX, f32::min),
                down.fold(f32::MIN, f32::max),
            ]
        };
        legs.sort_by(|a, b| tall(a)[0].total_cmp(&tall(b)[0]));
        assert!(legs.len() >= 4, "{pitch}: {}", legs.len());
        // Where the legs of one end the tip of the next begins.
        for pair in legs.as_chunks::<2>().0.windows(2) {
            assert!((tall(&pair[0][0])[1] - tall(&pair[1][0])[0]).abs() < 0.1);
        }
    }
}

#[test]
fn the_plain_view_shows_nothing_of_what_is_outside() {
    // The flight path marker is the only ring there.
    let rings = |crew: &Crew| {
        let mut rings = crew.painted_in(layout().between_tapes(), Theme::GREEN);
        rings.retain(|mark| matches!(mark.shape, Shape::Ring(_)));
        rings.len()
    };
    assert_eq!(rings(&held(true, 0.0, 2.0)), 1);
    assert_eq!(rings(&held(false, 0.0, 2.0)), 0);
}

/// Pages 303 and 304.
#[test]
fn the_bars_are_hollow_by_hand_solid_with_the_autopilot_and_gone_without_attitude() {
    let mut crew = held(true, 0.0, 0.0);
    let shapes = |crew: &Crew| {
        let mut sides: Vec<(bool, Shape)> = Vec::new();
        for cue in cues(crew) {
            sides.push((cue.middle().x > layout().centre.x, cue.shape));
        }
        sides.sort_by_key(|(right, _)| *right);
        sides
    };
    assert_eq!(shapes(&crew), []);
    crew.flier.send(Command::Afcs(AfcsKey::Director));
    crew.pass(0.2);
    let hollow = shapes(&crew);
    assert_eq!(hollow.len(), 2, "{hollow:?}");
    assert!(hollow.iter().all(|(_, shape)| *shape != Shape::Filled));
    crew.flier.hands = None;
    crew.flier.fault = |_| {};
    crew.flier.send(Command::Afcs(AfcsKey::Autopilot));
    crew.pass(0.2);
    let solid = [(false, Shape::Filled), (true, Shape::Filled)];
    assert_eq!(shapes(&crew), solid);
    crew.flier.fault = |sensed| sensed.attitude = None;
    crew.pass(0.2);
    assert_eq!(shapes(&crew), []);
}
