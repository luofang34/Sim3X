//! Of two things that lie over each other, what matters more is drawn over the other, has
//! its words where they belong, and is the one that is pressed.

use sim_glass::{Point, Rgba8, Theme, pt};

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::Obstacle;
use sim3x_avionics::sensed::{Sensed, Traffic};
use sim3x_avionics::suite::hazards::Threat;
use sim3x_avionics::suite::settings::Shown;

use super::super::album::set_map;
use super::super::crew::Crew;
use super::super::drawn::{on_screen, projection};
use super::super::painted::{Mark, Shape};
use super::{among, other};
use crate::unit::act::Page;

/// An aircraft that comes toward the crew and one beside it that flies along.
fn two(sensed: &mut Sensed) {
    let toward = other(sensed, "ALERT", [1.0, 0.0, 300.0]);
    let toward = Traffic {
        track_deg: toward.track_deg.map(|deg| deg + 180.0),
        ..toward
    };
    sensed.traffic = Some(vec![toward, other(sensed, "OTHER", [1.02, 0.5, 400.0])]);
}

/// The crew with the two around it.
fn between_two() -> Crew {
    let crew = among(two);
    let threats = crew.flier.suite.hazards.traffic.iter();
    let threats: Vec<_> = threats.map(|track| track.threat).collect();
    assert_eq!(threats, [Threat::Alert, Threat::Near]);
    crew
}

/// The disc of an alert. The sign of the receiver, drawn after it, has one too.
fn is_alert(mark: &Mark) -> bool {
    matches!(mark.shape, Shape::Disc(_)) && mark.colour == Theme::YELLOW
}

#[test]
fn an_alert_lies_over_other_traffic_on_the_map_and_on_the_page() {
    let mut crew = between_two();
    set_map(&mut crew, |map| {
        (map.traffic.labels, map.traffic.idents) = (Shown::On, Shown::On);
    });
    for page in [Page::Map, Page::Traffic] {
        crew.unit.state.show(page);
        crew.look();
        let marks = crew.painted();
        let alert = marks.iter().position(is_alert).unwrap();
        let is_other = |mark: &Mark| mark.shape == Shape::Word("OTHER".to_owned());
        let other = marks.iter().rposition(is_other).unwrap();
        assert!(alert > other, "{page:?}: {alert} {other}");
    }
}

#[test]
fn an_alert_is_pressed_before_the_traffic_beneath_it() {
    let mut crew = between_two();
    crew.unit.state.show(Page::Traffic);
    crew.look();
    let marks = crew.painted();
    let at = marks.iter().find(|mark| is_alert(mark)).unwrap().middle();
    crew.finger(&[at]);
    assert_eq!(crew.unit.state.hazards.chosen.as_deref(), Some("ALERT"));
}

/// A mast `right` pixels to the right of the middle of the upper half of the map, with its
/// top `above_ft` over the aircraft.
fn mast(crew: &Crew, right: f32, above_ft: f64) -> Obstacle {
    let map = projection(crew);
    let middle = map.rect.centre();
    let [lat, lon] = map.unproject(pt(middle.x + right, middle.y - 150.0));
    Obstacle {
        at: LatLon::new(lat, lon),
        top_msl_ft: (crew.flier.suite.sensed.gps.unwrap().altitude_ft + above_ft).round(),
        height_ft: 500.0,
        lighted: false,
    }
}

fn is_sign(mark: &Mark, foot: Point, colour: Rgba8) -> bool {
    let at = mark.middle();
    let beside = (at.x - foot.x).abs() < 8.0 && (-16.0..3.0).contains(&(at.y - foot.y));
    mark.shape == Shape::Filled && mark.colour == colour && beside
}

/// Where the heights of `mast` are lettered.
fn heights(crew: &Crew, mast: &Obstacle) -> Option<Point> {
    let text = format!("{:.0}({:.0})", mast.top_msl_ft, mast.height_ft);
    crew.words(&text).first().map(Mark::middle)
}

#[test]
fn a_mast_as_high_as_the_aircraft_lies_over_a_low_one_and_is_lettered_first() {
    let mut crew = Crew::aboard();
    let [red, low] = [mast(&crew, 0.0, 0.0), mast(&crew, 5.0, -2_500.0)];
    let foot = |crew: &Crew, mast: &Obstacle| on_screen(&projection(crew), mast.at);
    for page in [Page::Map, Page::Terrain] {
        crew.unit.state.show(page);
        crew.look();
        for masts in [vec![red, low], vec![low, red]] {
            crew.unit.cache.around.obstacles = masts;
            crew.look();
            let marks = crew.painted();
            let first = |foot, colour| marks.iter().position(|mark| is_sign(mark, foot, colour));
            let last = |foot, colour| marks.iter().rposition(|mark| is_sign(mark, foot, colour));
            let of_red = first(foot(&crew, &red), Theme::RED).unwrap();
            let of_low = last(foot(&crew, &low), Theme::WHITE).unwrap();
            assert!(of_red > of_low, "{page:?}: {of_red} {of_low}");
            let beneath = foot(&crew, &red).y + 9.0;
            let at = heights(&crew, &red).unwrap();
            assert!((at.y - beneath).abs() < 0.1, "{page:?} {at:?}");
        }
    }
}

#[test]
fn of_two_masts_alike_the_nearer_one_is_lettered_where_it_belongs() {
    let mut crew = Crew::aboard();
    // The farther one is the higher.
    let [near, far] = [mast(&crew, 0.0, -300.0), mast(&crew, -9.0, -200.0)];
    let gone = crew.flier.at.distance_nm(far.at) - crew.flier.at.distance_nm(near.at);
    assert!(gone > 0.0);
    crew.unit.cache.around.obstacles = vec![far, near];
    crew.look();
    let foot = on_screen(&projection(&crew), near.at);
    let at = heights(&crew, &near).unwrap();
    assert!((at.x - foot.x).hypot(at.y - foot.y - 9.0) < 0.1, "{at:?}");
}

#[test]
fn masts_at_one_place_have_one_sign_with_the_height_of_the_highest() {
    let mut crew = Crew::aboard();
    let [one, higher, apart] = [
        mast(&crew, 0.0, -300.0),
        mast(&crew, 1.0, -200.0),
        mast(&crew, 60.0, -400.0),
    ];
    crew.unit.cache.around.obstacles = vec![one, higher, apart];
    crew.look();
    let told = [one, higher, apart].map(|mast| heights(&crew, &mast).is_some());
    assert_eq!(told, [false, true, true]);
    // One of another danger, or with a light, has its own.
    let red = mast(&crew, 1.0, 100.0);
    let lit = Obstacle {
        lighted: true,
        ..one
    };
    crew.unit.cache.around.obstacles = vec![one, red, lit];
    crew.look();
    let foot = on_screen(&projection(&crew), red.at);
    let marks = crew.painted();
    assert!(marks.iter().any(|mark| is_sign(mark, foot, Theme::RED)));
}

/// Whether anything of a sign with its foot at `foot` lies over `letters`.
fn covers(marks: &[Mark], foot: Point, letters: Point) -> bool {
    let mut signs = marks.iter().filter(|mark| mark.colour == Theme::RED);
    signs.any(|mark| {
        let at = mark.middle();
        let of_sign = (at.x - foot.x).abs() < 11.0 && (-32.0..3.0).contains(&(at.y - foot.y));
        let on_letters = (at.x - letters.x).abs() < 18.0 && (at.y - letters.y).abs() < 4.5;
        of_sign && on_letters
    })
}

#[test]
fn heights_stay_clear_of_all_of_a_tall_sign() {
    let mut crew = Crew::aboard();
    // The heights of the one would stand where the rays of the other are.
    let map = projection(&crew);
    let low = mast(&crew, 0.0, -2_500.0);
    let foot = on_screen(&map, low.at);
    let [lat, lon] = map.unproject(pt(foot.x - 4.0, foot.y + 34.0));
    let tall = Obstacle {
        at: LatLon::new(lat, lon),
        height_ft: 1_500.0,
        lighted: true,
        ..mast(&crew, 0.0, 0.0)
    };
    crew.unit.cache.around.obstacles = vec![tall, low];
    crew.look();
    let at = heights(&crew, &low).unwrap();
    let marks = crew.painted();
    let tall_foot = on_screen(&map, tall.at);
    assert!(
        marks
            .iter()
            .any(|mark| is_sign(mark, tall_foot, Theme::RED))
    );
    assert!(!covers(&marks, tall_foot, at), "{at:?} {tall_foot:?}");
}
