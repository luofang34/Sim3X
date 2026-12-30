//! What shows round the aircraft where it can be (sec. 8.1.2.1; fig. 8-17, 8-19 and 8-27).

use sim_glass::pt;
use sim3x_chart::rings::LevelsOff;
use sim3x_navigator::{MapRange, TrackVector};

use super::*;

/// The radius of the ring: twice the length of the scale.
const RADIUS: f32 = 92.0;

/// The ring, if it is there.
fn ring(page: &Ink) -> Option<Rect> {
    let is_one = |line: &&Shape| {
        let [wide, high] = [line.over.w, line.over.h];
        line.colour == Theme::WHITE && is_near(wide.into(), 184.0) && is_near(high.into(), 184.0)
    };
    page.strokes.iter().find(is_one).map(|line| line.over)
}

/// The letters on the ring, by their places: to the right of the middle, and under it.
fn letters(page: &Ink) -> Vec<(&str, [f32; 2])> {
    let middle = on_screen(MAP).centre();
    let words = page.words.iter().map(|word| {
        let at = word.over.centre();
        (word.text.as_str(), [at.x - middle.x, at.y - middle.y])
    });
    let is_on_it = |[x, y]: [f32; 2]| (0.7..0.95).contains(&(x.hypot(y) / RADIUS));
    words
        .filter(|(word, at)| matches!(*word, "N" | "E" | "S" | "W") && is_on_it(*at))
        .collect()
}

#[test]
fn the_ring_is_twice_as_far_away_as_the_scale_is_long_and_says_so() {
    for (closer, words) in [(0, "10 NM"), (1, "8 NM"), (2, "5 NM")] {
        let page = ink(&zoomed(mapping(), Zoom::In, closer));
        let over = ring(&page).unwrap();
        let middle = on_screen(MAP).centre();
        assert!(is_near(over.centre().x.into(), middle.x.into()));
        assert!(is_near(over.centre().y.into(), middle.y.into()));
        let label = page.word(words).over.centre();
        let far = (label.x - middle.x).hypot(label.y - middle.y);
        assert!(is_near(far.into(), RADIUS.into()), "{words}: {far}");
        assert!(label.x < middle.x && label.y < middle.y, "{words}");
    }
    let page = ink(&mapping_with(|setup| setup.own.ring = false));
    assert_eq!(ring(&page), None);
    assert!(letters(&page).is_empty() && !page.says("10 NM"));
}

/// The letters go by the magnetic north, which lies 15 degrees east of the true one here.
#[test]
fn the_letters_on_the_ring_go_by_the_magnetic_north() {
    let far = 0.83 * RADIUS;
    let turned = |clockwise_deg: f32| {
        let (sin, cos) = clockwise_deg.to_radians().sin_cos();
        [far * sin, -far * cos]
    };
    let mut north = mapping_with(|setup| setup.own.north_up_from = Some(MapRange::Ft250));
    let found = ink(&north);
    let found = letters(&found);
    let wanted = [("N", 15.0), ("E", 105.0), ("S", 195.0), ("W", 285.0)];
    assert_eq!(found.len(), 4, "{found:?}");
    for ((word, at), (letter, deg)) in found.into_iter().zip(wanted) {
        assert_eq!(word, letter);
        let there = turned(deg);
        let off = (at[0] - there[0]).hypot(at[1] - there[1]);
        assert!(off < 1.0, "{word}: {at:?} {there:?}");
    }
    north.inputs.variation.deg = None;
    north.inputs.heading = None;
    north.wait(0.25);
    let page = ink(&north);
    assert!(letters(&page).is_empty());
    assert!(ring(&page).is_some());
}

/// The cyan lines on the map that lie to the right of its middle.
fn cyan(page: &Ink) -> Vec<Rect> {
    let map = on_screen(MAP);
    let is_one = |line: &&Shape| {
        line.colour == Theme::CYAN && lies_in(line.over, map) && line.over.x >= map.centre().x - 0.5
    };
    page.strokes
        .iter()
        .filter(is_one)
        .map(|line| line.over)
        .collect()
}

/// The bench flies east with 180 knots: in a minute it is 3 miles away, 27.6 pixels.
#[test]
fn a_line_on_the_track_leads_to_where_the_aircraft_will_be() {
    let up = |vector: TrackVector, knots: f64| {
        let mut bench = mapping_with(|setup| {
            setup.own.vector = vector;
            setup.own.north_up_from = Some(MapRange::Ft250);
        });
        let report = bench.inputs.satellites.report.as_mut().unwrap();
        report.track = Direction::new(90.0).ok();
        report.ground_speed = GroundSpeed::new(knots).ok();
        bench.wait(0.25);
        let middle = on_screen(MAP).centre();
        let ends = cyan(&ink(&bench)).into_iter();
        ends.map(|line| line.right() - middle.x).fold(0.0, f32::max)
    };
    assert!(is_near(up(TrackVector::Seconds60, 180.0).into(), 27.6));
    assert!(is_near(up(TrackVector::Minutes2, 180.0).into(), 55.2));
    assert_eq!(up(TrackVector::Minutes2, 0.0), 0.0);
    assert_eq!(up(TrackVector::Off, 180.0), 0.0);
}

/// Fig. 8-27.
#[test]
fn an_arc_lies_where_the_aircraft_comes_to_the_altitude_that_is_selected() {
    let arc = |bench: &Bench, levels_off: Option<LevelsOff>| {
        let screen = bench.unit.screen().unwrap();
        let on_map = OnMap {
            levels_off,
            ..OnMap::default()
        };
        let page = Ink::of(&faces().navigator(&screen, &on_map).unwrap());
        cyan(&page).into_iter().reduce(|one, other| {
            let [left, top] = [one.x.min(other.x), one.y.min(other.y)];
            let [right, foot] = [
                one.right().max(other.right()),
                one.bottom().max(other.bottom()),
            ];
            Rect::new(left, top, right - left, foot - top)
        })
    };
    let north = |change: fn(&mut MapSetup)| {
        mapping_with(|setup| {
            setup.own.north_up_from = Some(MapRange::Ft250);
            setup.own.vector = TrackVector::Off;
            change(setup);
        })
    };
    let bench = north(|_| {});
    let there = Some(LevelsOff {
        from: HERE,
        track_deg: 90.0,
        nm: 10.0,
    });
    assert_eq!(arc(&bench, None), None);
    let over = arc(&bench, there).unwrap();
    let middle = on_screen(MAP).centre();
    let tip = pt(middle.x + RADIUS, middle.y);
    assert!((over.right() - tip.x).abs() < 1.0, "{over:?}");
    assert!((over.centre().y - tip.y).abs() < 1.0, "{over:?}");
    let aside = 2.0 * f64::from(RADIUS) * 45.0_f64.to_radians().sin();
    assert!((f64::from(over.h) - aside).abs() < 1.5, "{over:?}");
    let none = north(|setup| setup.own.altitude_arc = false);
    assert_eq!(arc(&none, there), None);
}
