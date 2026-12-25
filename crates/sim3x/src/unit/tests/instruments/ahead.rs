//! What synthetic vision makes of the ground and the runways ahead, from which side and from
//! how far.

use sim_glass::{Point, Rgba8, Theme};

use sim3x_avionics::demo::{FIELD, FIELD_FT, Flier};
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::hazards::HazardKind;

use super::super::album::instruments::{approaching, ridge};
use super::super::painted::{Mark, Shape};
use super::outside::{NET, view};
use super::{Crew, full, hold_attitude, layout};

/// Pixels a degree of the pitch scale over terrain has near its middle.
const PX_PER_DEG: f64 = 14.3;

/// Over flat ground `true_deg` is where the nose points: the direction on the ground of each
/// piece of the net that is not so far off that the ground is noticeably round.
fn net_directions(true_deg: f64) -> Vec<f64> {
    let mut crew = full().over_ground();
    crew.flier.at = FIELD.moved(270.0, 5.0);
    crew.flier.heading_true = true_deg;
    crew.flier.altitude_ft = 3_000.0;
    crew.pass(0.3);
    crew.flier.heading_true = true_deg;
    hold_attitude(&mut crew, 0.0, 0.0);
    let turned = crew.flier.heading_true;
    let above_ft = crew.flier.altitude_ft - FIELD_FT;
    let focal = PX_PER_DEG.to_degrees();
    // How far ahead and to the right a place on the ground is that is seen at a point.
    let ground = |at: &Point| {
        let down = f64::from(at.y - layout().centre.y);
        let right = f64::from(at.x - layout().centre.x);
        let ahead = above_ft * focal / down;
        (80.0..170.0)
            .contains(&down)
            .then_some([ahead, ahead * right / focal])
    };
    let mut found = Vec::new();
    for line in crew.painted_in(view(), NET) {
        for pair in line.at.windows(2) {
            let (Some(from), Some(to)) = (ground(&pair[0]), ground(&pair[1])) else {
                continue;
            };
            let off = (to[1] - from[1]).atan2(to[0] - from[0]).to_degrees();
            found.push((off + turned).rem_euclid(180.0));
        }
    }
    found
}

/// Whichever way the nose points, the lines run to true north and to true east. The round
/// Earth, which is left out here, turns them by up to two degrees at the edges.
#[test]
fn the_net_over_the_ground_is_oriented_with_true_north() {
    for true_deg in [0.0, 30.0, 200.0] {
        let found = net_directions(true_deg);
        let along = |deg: f64| {
            let off = |found: &&f64| (**found - deg + 90.0).rem_euclid(180.0) - 90.0;
            found.iter().filter(|found| off(found).abs() < 3.0).count()
        };
        let (north, east) = (along(0.0), along(90.0));
        assert!(north > 5 && east > 5, "{true_deg}: {north} and {east}");
        assert_eq!(north + east, found.len(), "{true_deg}: {found:?}");
    }
}

/// The runway of the field: the fill and the edges of the strip along it.
fn strip(crew: &Crew) -> [Rgba8; 2] {
    let mut marks = crew.painted();
    let long = |mark: &Mark| mark.at.len() > 20 && mark.at.iter().any(|at| view().contains(*at));
    marks.retain(long);
    let first = |shape: Shape| {
        let mut of = marks.iter().filter(|mark| mark.shape == shape);
        of.next().unwrap().colour
    };
    [first(Shape::Filled), first(Shape::Outline)]
}

/// The runway lies toward the east; the aircraft is south-west of it.
#[test]
fn a_runway_is_white_within_45_degrees_of_the_heading_and_gray_beyond() {
    for (off_deg, edge) in [(43.0, Theme::WHITE), (47.0, Rgba8::rgb(138, 142, 146))] {
        let mut crew = full().over_ground();
        crew.flier.at = FIELD.moved(225.0, 3.0);
        crew.flier.altitude_ft = 1_200.0;
        crew.flier.heading_true = 90.0 - off_deg;
        hold_attitude(&mut crew, 0.0, 2.0);
        let turned = crew.flier.heading_true;
        assert!((turned - 90.0 + off_deg).abs() < 0.5, "it has turned");
        assert_eq!(strip(&crew)[1], edge, "{off_deg} degrees off");
    }
}

#[test]
fn the_runway_of_the_approach_is_brighter_than_without_an_approach() {
    let bright = |crew: &Crew| {
        let fill = strip(crew)[0];
        u32::from(fill.r) + u32::from(fill.g) + u32::from(fill.b)
    };
    let selected = approaching("R09", 1.5, 0.0, 420.0);
    let mut plain = full().over_ground();
    plain.flier.at = FIELD.moved(270.0, 1.5);
    plain.flier.heading_true = 90.0;
    plain.flier.altitude_ft = 420.0;
    plain.pass(0.5);
    let (selected, plain) = (bright(&selected), bright(&plain));
    assert!(selected > plain + 60, "{selected} {plain}");
}

/// The ground takes the colour of the alert there is about it, and of no other.
#[test]
fn ground_is_shaded_yellow_for_a_caution_and_red_for_a_warning() {
    let mut crew = ridge(1_100.0, 90.0);
    for level in [AlertLevel::Caution, AlertLevel::Warning] {
        let alert = |flier: &Flier| flier.suite.hazards.terrain;
        let about = |flier: &Flier| alert(flier).is_some_and(|alert| alert.level == level);
        assert!(crew.flier.fly_until(60.0, about), "{level:?}");
        crew.pass(0.1);
        assert_eq!(alert(&crew.flier).unwrap().kind, HazardKind::Terrain);
        let shaded = [Theme::YELLOW, Theme::RED].map(|colour| {
            crew.painted_in(view(), Theme::with_alpha(colour, 150))
                .len()
                > 10
        });
        assert_eq!(
            shaded,
            [level == AlertLevel::Caution, level == AlertLevel::Warning]
        );
    }
}
