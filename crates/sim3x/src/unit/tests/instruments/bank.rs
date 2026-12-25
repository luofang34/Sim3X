//! The scale of the bank over the attitude, and the ball beneath it.

use sim_glass::{Point, Rect, Theme, pt};

use super::super::painted::{Mark, Shape};
use super::{Crew, faulty, full, hold_attitude, layout, set_up};

/// How far from the aircraft symbol the scale lies and what stands on it, pixels.
const AROUND: std::ops::Range<f32> = 105.0..150.0;

/// The distance of `at` from the aircraft symbol and its direction from there, degrees
/// clockwise from up.
fn polar(at: Point) -> [f32; 2] {
    let centre = layout().centre;
    let (right, up) = (at.x - centre.x, centre.y - at.y);
    [right.hypot(up), right.atan2(up).to_degrees()]
}

/// The marks of the scale, each with its direction and how long it is.
fn marks(crew: &Crew) -> Vec<[f32; 2]> {
    let mut found = Vec::new();
    for mark in crew.painted() {
        if mark.shape != Shape::Stroke || mark.at.len() != 2 || mark.colour != Theme::WHITE {
            continue;
        }
        let [inner, outer] = [polar(mark.at[0]), polar(mark.at[1])];
        let radial = (inner[1] - outer[1]).abs() < 0.1;
        if radial && AROUND.contains(&inner[0]) && AROUND.contains(&outer[0]) {
            found.push([inner[1], (outer[0] - inner[0]).abs()]);
        }
    }
    found.sort_by(|a, b| a[0].total_cmp(&b[0]));
    found
}

/// The triangles of `colour` on the scale: the direction of each, and whether it points away
/// from the aircraft symbol.
fn triangles(crew: &Crew, colour: sim_glass::Rgba8) -> Vec<(f32, bool)> {
    let area = Rect::centred(layout().centre, 300.0, 300.0);
    let on_scale = |mark: &Mark| {
        let around = mark.at.iter().all(|at| AROUND.contains(&polar(*at)[0]));
        mark.shape == Shape::Filled && mark.at.len() == 3 && around
    };
    let marks = crew.painted_in(area, colour).into_iter().filter(on_scale);
    let told = marks.map(|mark| {
        let mut corners: Vec<_> = mark.at.iter().map(|at| polar(*at)).collect();
        corners.sort_by(|a, b| a[0].total_cmp(&b[0]));
        // Two corners are as far out as each other, the third is the tip.
        let outward = corners[2][0] - corners[1][0] > corners[1][0] - corners[0][0];
        (corners[if outward { 2 } else { 0 }][1], outward)
    });
    told.collect()
}

/// Page 52: major marks at 30 and 60 degrees, minor ones at 10, 20 and 45, to the left and to
/// the right of an inverted white triangle at zero.
#[test]
fn the_scale_of_the_bank_has_the_marks_of_the_guide() {
    let mut crew = full();
    hold_attitude(&mut crew, 0.0, 0.0);
    let marks = marks(&crew);
    let expected = [
        -60.0, -45.0, -30.0, -20.0, -10.0, 10.0, 20.0, 30.0, 45.0, 60.0,
    ];
    assert_eq!(marks.len(), expected.len(), "{marks:?}");
    let long = |deg: f32| deg.abs() == 30.0 || deg.abs() == 60.0;
    let major = marks[2][1];
    for ([deg, length], at) in marks.into_iter().zip(expected) {
        assert!((deg - at).abs() < 0.1, "{deg} for {at}");
        let share = length / major;
        assert!(if long(at) { share > 0.95 } else { share < 0.7 }, "{at}");
    }
    let mut triangles = triangles(&crew, Theme::WHITE);
    triangles.sort_by_key(|(_, outward)| *outward);
    let [(zero, inverted), (pointer, outward)] = triangles[..] else {
        panic!("{triangles:?}");
    };
    assert!(!inverted && outward);
    assert!(zero.abs() < 0.1 && pointer.abs() < 0.1);
}

/// Pages 53 and 54: the scale of the ground pointer is anchored to the horizon and its pointer
/// stays; that of the sky pointer stays, and its pointer goes opposite to the roll.
#[test]
fn the_scale_turns_with_the_horizon_or_its_pointer_does() {
    for roll in [20.0, -20.0] {
        for (sky, scale_turned) in [(false, true), (true, false)] {
            let mut crew = full();
            // A unit that nobody has configured has the ground pointer.
            assert!(!crew.flier.suite.settings.pfd.sky_pointer);
            set_up(&mut crew, |pfd| pfd.sky_pointer = sky);
            hold_attitude(&mut crew, roll, 0.0);
            let turned = -roll as f32;
            let [scale, pointer] = if scale_turned {
                [turned, 0.0]
            } else {
                [0.0, turned]
            };
            for (deg, outward) in triangles(&crew, Theme::WHITE) {
                let at = if outward { pointer } else { scale };
                assert!((deg - at).abs() < 0.2, "{deg} for {at}, sky: {sky}");
            }
            let marks = marks(&crew);
            assert!((marks[0][0] - (scale - 60.0)).abs() < 0.2, "{marks:?}");
        }
    }
}

/// Page 52: green pointers at the bank of a standard-rate turn, which is 16 degrees at 105
/// knots of true airspeed.
#[test]
fn green_pointers_stand_at_the_bank_of_a_standard_rate_turn_until_they_are_hidden() {
    let mut crew = full();
    hold_attitude(&mut crew, 0.0, 0.0);
    let mut green = triangles(&crew, Theme::GREEN);
    green.sort_by(|a, b| a.0.total_cmp(&b.0));
    let [(left, _), (right, _)] = green[..] else {
        panic!("{green:?}");
    };
    assert!((left + 16.0).abs() < 0.5 && (right - 16.0).abs() < 0.5);
    set_up(&mut crew, |pfd| pfd.standard_rate = false);
    assert!(triangles(&crew, Theme::GREEN).is_empty());
}

/// How far right of the aircraft symbol the ball is.
fn ball(crew: &Crew) -> f32 {
    let centre = layout().centre;
    let mut discs = crew.painted();
    discs.retain(|mark| {
        let below = mark.at[0].y - centre.y;
        let near = (mark.at[0].x - centre.x).abs() < 90.0;
        matches!(mark.shape, Shape::Disc(radius) if radius > 9.0)
            && near
            && (60.0..180.0).contains(&below)
    });
    let at: Point = discs[0].at[0];
    assert!(discs.iter().all(|disc| disc.at[0] == at), "one ball");
    let post = Rect::centred(pt(centre.x, at.y), 60.0, 4.0);
    assert_eq!(
        crew.painted()
            .iter()
            .filter(|mark| mark.colour == Theme::WHITE
                && mark.shape == Shape::Filled
                && mark.at.len() == 4
                && post.contains(mark.middle()))
            .count(),
        2,
        "a line at each side of its middle"
    );
    at.x - centre.x
}

/// Page 52: slip and skid are shown by the place of the ball, which lies to the side the
/// occupants are pressed to.
#[test]
fn the_ball_lies_below_the_aircraft_and_goes_to_the_side_all_things_are_pressed_to() {
    assert!(ball(&full()).abs() < 0.1);
    let pushed_right = faulty(|sensed| {
        if let Some(attitude) = &mut sensed.attitude {
            attitude.lateral_g = 0.1;
        }
    });
    assert!(ball(&pushed_right) < -15.0);
    let pushed_left = faulty(|sensed| {
        if let Some(attitude) = &mut sensed.attitude {
            attitude.lateral_g = -0.1;
        }
    });
    assert!(ball(&pushed_left) > 15.0);
}
