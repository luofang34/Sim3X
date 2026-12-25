//! The symbols of other aircraft.

use sim_glass::{FaceId, Faces, Point, Theme};

use sim3x_avionics::sensed::{Sensed, Traffic};
use sim3x_avionics::suite::hazards::Threat;
use sim3x_avionics::suite::settings::MapType;

use super::super::album::show_page;
use super::super::crew::Crew;
use super::super::drawn::{on_screen, projection};
use super::super::hazards::{among, other};
use super::super::ink::{Fill, Ink};
use crate::unit::act::{HazardAct, MapAct, Page};

/// Symbols and their labels share the centre of the projected pixel.
fn pixel(at: Point) -> Point {
    sim_glass::pt(at.x.floor() + 0.5, at.y.floor() + 0.5)
}

fn apart(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Page 229: traffic that is lit has a disc of 19 pixels of radius. Pages 228, 230 and 237:
/// the line along its track ends 44 from its middle.
#[test]
fn traffic_that_is_lit_and_the_line_along_its_track_are_those_of_the_figures() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Map);
    crew.pass(0.5);
    let other = |crew: &Crew| {
        let mut traffic = crew.flier.suite.hazards.traffic.iter();
        let other = traffic
            .find(|track| track.threat != Threat::Ground)
            .unwrap();
        other.traffic.at
    };
    crew.unit.state.map.act(MapAct::Go(other(&crew)));
    crew.look();
    crew.unit.state.map.cursor = Some(other(&crew));
    crew.look();
    let at = pixel(on_screen(&projection(&crew), other(&crew)));
    let ink = Ink::of(crew.frame());
    let there = ink.fills.iter().filter(|fill| apart(fill.at, at) < 0.5);
    let discs: Vec<_> = there.map(|fill| (fill.colour, fill.over.w / 2.0)).collect();
    let white =
        |(colour, radius): &(_, f32)| *colour == Theme::WHITE && (radius - 19.0).abs() < 0.1;
    assert!(discs.iter().any(white), "{discs:?}");
    let ahead = ink.lines.iter().filter(|line| line.points.len() == 2);
    let ends =
        |line: &[Point]| apart(line[0], at) < 11.0 && (apart(line[1], at) - 44.0).abs() < 0.1;
    assert!(ahead.filter(|line| ends(&line.points)).count() > 0);
}

/// Page 230: of an alert past the outer ring the half toward the aircraft is lit.
#[test]
fn the_lit_half_of_an_alert_off_the_scale_is_toward_the_middle() {
    fn from_the_left(sensed: &mut Sensed) {
        let own = sensed.gps.unwrap().track_deg;
        let fast = Traffic {
            track_deg: Some(own + 77.0),
            ground_speed_kt: 500.0,
            ..other(sensed, "LEFT", [2.4, -90.0, 100.0])
        };
        sensed.traffic = Some(vec![fast]);
    }
    let mut crew = among(from_the_left);
    crew.unit.state.hazards.act(HazardAct::ZoomTraffic(1));
    show_page(&mut crew, Page::Traffic);
    assert_eq!(crew.lettered("TA OFF SCALE"), 1);
    let ink = Ink::of(crew.frame());
    let half = ink.fills.iter();
    let half = half.filter(|fill| fill.colour == Theme::YELLOW && fill.corners == 17);
    let half: Vec<_> = half.collect();
    assert_eq!(half.len(), 1, "{half:?}");
    let dark = |fill: &&Fill| fill.corners == 0 && (fill.over.w - 19.0).abs() < 0.1;
    let whole = ink.fills.iter().find(dark).unwrap();
    // The aircraft stands to its right.
    let [toward, along] = [half[0].over.w, half[0].over.h];
    assert!(half[0].at.x > whole.at.x + 3.0, "{half:?} {whole:?}");
    assert!((toward - 9.5).abs() < 1.5 && (along - 19.0).abs() < 1.0);
}

/// Page 248 has an aircraft on a light chart: an arrowhead 14 pixels long and as wide, of thin
/// white lines, dark inside and round it. There and on page 237 the digits of its height are in
/// the middle and the sign before them stands out to the left.
#[test]
fn an_aircraft_is_white_with_a_dark_edge_on_every_chart_and_its_digits_are_in_the_middle() {
    fn one(sensed: &mut Sensed) {
        sensed.traffic = Some(vec![other(sensed, "AB1", [4.0, 60.0, 1_500.0])]);
    }
    let faces = Faces::load().unwrap();
    for map_type in [MapType::Vfr, MapType::Ifr] {
        let mut crew = among(one);
        show_page(&mut crew, Page::Map);
        crew.flier.suite.settings.map.map_type = map_type;
        crew.pass(0.5);
        let track = &crew.flier.suite.hazards.traffic[0];
        let at = pixel(on_screen(&projection(&crew), track.traffic.at));
        let ink = Ink::of(crew.frame());
        let sign = |fill: &&Fill| fill.corners == 4 && apart(fill.at, at) < 4.0;
        let sign: Vec<_> = ink.fills.iter().filter(sign).collect();
        assert_eq!(sign.len(), 1, "{map_type:?}: {sign:?}");
        assert_eq!(sign[0].colour, Theme::BLACK);
        let word = ink.words.iter().find(|word| word.text == "+15").unwrap();
        assert_eq!((word.colour, word.edge), (Theme::WHITE, Some(Theme::BLACK)));
        let wide = |text| faces.width(FaceId::Bold, word.size, text).unwrap();
        let middle = word.at.x + wide("+15") - wide("15") / 2.0;
        assert!((middle - at.x).abs() <= 0.51, "{middle} {at:?}");
    }
}

/// Page 246: while one aircraft is picked out the arrowheads of the others are 12.4 pixels long
/// and 12.7 wide, their lines included.
#[test]
fn an_aircraft_that_stands_back_is_a_little_smaller() {
    fn two(sensed: &mut Sensed) {
        sensed.traffic = Some(vec![
            other(sensed, "AB1", [4.0, 60.0, 1_500.0]),
            other(sensed, "AB2", [4.0, 250.0, 1_500.0]),
        ]);
    }
    let mut crew = among(two);
    show_page(&mut crew, Page::Traffic);
    let signs = |crew: &Crew| {
        let ink = Ink::of(crew.frame());
        let fills = ink.fills.iter();
        // Both fly as the aircraft does, so that their arrowheads point up.
        let signs = fills.filter(|fill| fill.corners == 4 && fill.colour == Theme::BLACK);
        let signs = signs.map(|fill| [fill.over.h + 1.3, fill.over.w + 1.3]);
        let signs = signs.filter(|sides| sides.iter().all(|side| (8.0..18.0).contains(side)));
        signs.collect::<Vec<_>>()
    };
    assert_eq!(signs(&crew).len(), 2);
    let pick = HazardAct::Choose(Some("AB1".to_owned()));
    crew.unit.state.hazards.act(pick);
    crew.look();
    let sides = signs(&crew);
    let near = |[long, wide]: &&[f32; 2]| (long - 12.4).abs() < 1.5 && (wide - 12.7).abs() < 1.5;
    assert_eq!(
        (sides.len(), sides.iter().filter(near).count()),
        (2, 1),
        "{sides:?}"
    );
}
