//! The sign of an aircraft, as the guide's figures on pages 237, 241, 246 and 248 draw it.

use sim_glass::{FaceId, Faces, Point, Rgba8, Theme, pt};

use sim3x_avionics::sensed::{Sensed, Traffic};

use super::super::crew::Crew;
use super::super::drawn::{on_screen, projection};
use super::super::ink::{Ink, Word};
use super::{among, other};
use crate::unit::act::{Act, HazardAct, Page};

/// The aircraft here: one close by, one of no concern above and one below.
const HEIGHTS: [(&str, &str); 3] = [("NEAR", "+10"), ("OVER", "+20"), ("UNDER", "-21")];

/// The three, each so many hundredths of a mile farther off.
fn three<const FARTHER: u8>(sensed: &mut Sensed) {
    let off = |nm: f64| nm + f64::from(FARTHER) / 100.0;
    let climbing = Traffic {
        vs_fpm: 900.0,
        ..other(sensed, "OVER", [off(5.0), 300.0, 2_000.0])
    };
    sensed.traffic = Some(vec![
        other(sensed, "NEAR", [off(4.0), 60.0, 1_000.0]),
        climbing,
        other(sensed, "UNDER", [off(5.0), 220.0, -2_100.0]),
    ]);
}

/// The crew with the three in one place after the other within a pixel.
fn crews() -> [Crew; 5] {
    [three::<0>, three::<1>, three::<2>, three::<3>, three::<4>].map(among)
}

fn word<'a>(ink: &'a Ink, text: &str) -> &'a Word {
    let mut words = ink.words.iter();
    words.find(|word| word.text == text).unwrap()
}

/// Where the sign of `ident` stands on the map: in the middle of the pixel its place is in.
fn stands(crew: &Crew, ident: &str) -> Point {
    let heard = &crew.flier.suite.hazards.traffic;
    let track = heard.iter().find(|track| track.traffic.ident == ident);
    let place = on_screen(&projection(crew), track.unwrap().traffic.at);
    pt(place.x.floor() + 0.5, place.y.floor() + 0.5)
}

fn apart(one: Point, other: Point) -> f32 {
    (one.x - other.x).hypot(one.y - other.y)
}

/// The colour that the arrowhead at `at` is filled with.
fn inside(ink: &Ink, at: Point) -> Rgba8 {
    let bodies = ink.fills.iter().filter(|fill| fill.corners == 4);
    let body = bodies.min_by(|a, b| apart(a.at, at).total_cmp(&apart(b.at, at)));
    let body = body.unwrap();
    assert!(apart(body.at, at) < 4.0, "{body:?} {at:?}");
    body.colour
}

#[test]
fn the_digits_of_a_height_are_over_or_under_the_middle_of_its_aircraft() {
    let faces = Faces::load().unwrap();
    for crew in crews() {
        let ink = Ink::of(crew.frame());
        for (ident, height) in HEIGHTS {
            let at = stands(&crew, ident);
            let word = word(&ink, height);
            let wide = |text: &str| faces.width(FaceId::Bold, word.size, text).unwrap();
            let middle = word.at.x + wide(height) - wide(&height[1..]) / 2.0;
            assert!((middle - at.x).abs() <= 0.5, "{height}: {middle} {at:?}");
            // From the middle of an arrowhead to the edge of the letters that faces it.
            let gap = (word.at.y - at.y).abs() - word.size / 2.0;
            assert!((gap - 13.6).abs() <= 0.6, "{height}: {gap}");
            assert_eq!(height.starts_with('+'), word.at.y < at.y);
        }
    }
}

/// The guide draws the name of an aircraft beneath it, whichever side its height is on.
#[test]
fn the_name_of_an_aircraft_is_under_its_middle() {
    let faces = Faces::load().unwrap();
    for crew in crews() {
        let ink = Ink::of(crew.frame());
        for (ident, height) in HEIGHTS {
            let at = stands(&crew, ident);
            let name = word(&ink, ident);
            let wide = faces.width(FaceId::Bold, name.size, ident).unwrap();
            let middle = name.at.x + wide / 2.0;
            assert!((middle - at.x).abs() <= 1.0, "{ident}: {middle} {at:?}");
            assert!(name.at.y > at.y + name.size / 2.0, "{ident}");
            let digits = word(&ink, height);
            assert!((name.at.y - digits.at.y).abs() > name.size * 0.8, "{ident}");
        }
    }
}

#[test]
fn the_letters_beside_an_aircraft_begin_and_stand_on_whole_pixels() {
    let mut within = Vec::new();
    for crew in crews() {
        let ink = Ink::of(crew.frame());
        for (ident, height) in HEIGHTS {
            for text in [ident, height] {
                let word = word(&ink, text);
                let foot = word.at.y + word.size / 2.0;
                for edge in [word.at.x, foot] {
                    assert!((edge - edge.round()).abs() < 1e-3, "{text}: {edge}");
                }
            }
            let track = &crew.flier.suite.hazards.traffic;
            let track = track.iter().find(|track| track.traffic.ident == ident);
            let place = on_screen(&projection(&crew), track.unwrap().traffic.at);
            within.push((place.x.fract() * 4.0) as i32);
        }
    }
    within.sort_unstable();
    within.dedup();
    assert_eq!(within, [0, 1, 2, 3], "in every part of a pixel");
}

#[test]
fn only_an_aircraft_close_by_is_light_inside() {
    let crew = among(three::<0>);
    let ink = Ink::of(crew.frame());
    assert_eq!(inside(&ink, stands(&crew, "NEAR")), Theme::WHITE);
    for ident in ["OVER", "UNDER"] {
        assert_eq!(inside(&ink, stands(&crew, ident)), Theme::BLACK);
    }
}

#[test]
fn one_that_is_picked_out_keeps_its_look_and_its_letters_their_place() {
    let mut crew = among(three::<0>);
    crew.unit.state.show(Page::Traffic);
    crew.look();
    let seen = |crew: &Crew| {
        let ink = Ink::of(crew.frame());
        let height = word(&ink, "+20").at;
        (height, inside(&ink, pt(height.x + 20.0, height.y + 20.0)))
    };
    let before = seen(&crew);
    let pick = Act::Hazard(HazardAct::Choose(Some("OVER".to_owned())));
    crew.tap_on(|act| *act == pick);
    assert_eq!(seen(&crew), before);
    let ink = Ink::of(crew.frame());
    let discs = ink.fills.iter().filter(|fill| fill.corners == 0);
    let mut discs = discs.filter(|disc| disc.colour == Theme::WHITE);
    // 42 pixels across, as on p. 246.
    assert!(discs.any(|disc| (disc.over.w - 42.0).abs() < 1.0));
}
