//! Pieces, the plane turns are worked out on, and the turn between two lines.

use crate::earth::{LatLon, wrap_180, wrap_360};
use crate::legs::corner::{Shape, corner};
use crate::legs::plane::{Plane, Point};
use crate::legs::{Pace, Segment, Side, Wind, turn_bank_deg};

use super::{PLACES, TURNING};

#[test]
fn a_line_is_measured_like_a_course_line() {
    for from in PLACES {
        for course_deg in [0.0, 47.0, 180.0, 271.0] {
            let line = Segment::Line {
                from,
                course_deg,
                length_nm: 20.0,
            };
            let at = line.place(8.0).moved(line.course_at(8.0) + 90.0, 1.5);
            let located = line.locate(at);
            let about = at.about(from, course_deg);
            assert!((located.along_nm - about.along_nm).abs() < 1e-9);
            assert!((located.across_nm - about.across_nm).abs() < 1e-9);
            assert!((located.across_nm - 1.5).abs() < 1e-6, "{located:?}");
            assert_eq!(located.radius_nm, None);
        }
    }
}

#[test]
fn right_of_an_arc_is_right_of_its_course() {
    for centre in PLACES {
        for turn in [Side::Left, Side::Right] {
            let arc = Segment::Arc {
                centre,
                radius_nm: 7.0,
                turn,
                from_deg: 300.0,
                sweep_deg: 200.0,
            };
            for along_nm in [0.0, 5.0, 20.0, arc.length_nm()] {
                let course_deg = arc.course_at(along_nm);
                let at = arc.place(along_nm).moved(course_deg + 90.0, 0.4);
                let located = arc.locate(at);
                // Square to the course at a place is along the radius there.
                assert!((located.across_nm - 0.4).abs() < 1e-3, "{located:?}");
                assert!((located.along_nm - along_nm).abs() < 1e-2, "{located:?}");
                assert!(wrap_180(located.course_deg - course_deg).abs() < 0.1);
                assert_eq!(located.radius_nm, Some(turn.sign() * 7.0));
            }
            let before = arc.locate(centre.moved(300.0 - turn.sign() * 10.0, 7.0));
            assert!(before.along_nm < -1.0, "{before:?}");
        }
    }
}

#[test]
fn the_plane_keeps_places_and_courses() {
    for origin in PLACES {
        for ahead_deg in [0.0, 130.0, 300.0] {
            let plane = Plane::at(origin, ahead_deg);
            for bearing in [10.0, 100.0, 220.0, 350.0] {
                let at = origin.moved(bearing, 40.0);
                assert!(plane.place(plane.point(at)).distance_nm(at) < 1e-9);
                // The great circle back to the origin leads through it on the plane too.
                let back = plane.heading_deg(at, at.course_deg(origin));
                let to_origin = Point::ZERO.minus(plane.point(at)).heading_deg();
                assert!(wrap_180(back - to_origin).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn a_great_circle_is_nearly_straight_on_the_plane() {
    for origin in PLACES {
        let plane = Plane::at(origin, 0.0);
        for bearing in [0.0, 60.0, 200.0] {
            let from = origin.moved(bearing, 10.0);
            let course_deg = from.course_deg(origin) + 60.0;
            let line = Segment::Line {
                from,
                course_deg,
                length_nm: 40.0,
            };
            let ahead = Point::unit(plane.heading_deg(from, course_deg));
            for along_nm in [10.0, 25.0, 40.0] {
                let flat = plane.point(from).plus(ahead.times(along_nm));
                let off = plane.place(flat).distance_nm(line.place(along_nm));
                assert!(off < 0.01, "{off} at {along_nm}");
            }
        }
    }
}

/// How far the turn's circle is from touching a line.
fn miss_nm(shape: &Shape, centre: LatLon, radius_nm: f64) -> f64 {
    match *shape {
        Shape::Line {
            through,
            course_deg,
        } => centre.about(through, course_deg).across_nm.abs() - radius_nm,
        Shape::Arc {
            centre: round,
            radius_nm: wide,
            ..
        } => {
            let apart = round.distance_nm(centre);
            let inside = apart - (wide - radius_nm);
            let outside = apart - (wide + radius_nm);
            if inside.abs() < outside.abs() {
                inside
            } else {
                outside
            }
        }
    }
}

#[test]
fn a_corner_touches_both_lines() {
    const RADIUS_NM: f64 = 0.8;
    for at in PLACES {
        for into_deg in [0.0, 100.0, 250.0] {
            for bend in [-110.0, -45.0, -3.0, 3.0, 45.0, 110.0] {
                let line = |course_deg| Shape::Line {
                    through: at,
                    course_deg: wrap_360(course_deg),
                };
                let arc = |course_deg: f64, turn: Side| Shape::Arc {
                    centre: at.moved(course_deg + turn.sign() * 90.0, 9.0),
                    radius_nm: 9.0,
                    turn,
                };
                let out_deg = into_deg + bend;
                for (into, out) in [
                    (line(into_deg), line(out_deg)),
                    (line(into_deg), arc(out_deg, Side::Left)),
                    (line(into_deg), arc(out_deg, Side::Right)),
                    (arc(into_deg, Side::Left), line(out_deg)),
                    (arc(into_deg, Side::Right), line(out_deg)),
                    (arc(into_deg, Side::Left), arc(out_deg, Side::Right)),
                ] {
                    let turn = corner(at, &into, &out, RADIUS_NM)
                        .unwrap_or_else(|| panic!("no turn: {into:?} {out:?}"));
                    assert_eq!(turn.turn, Side::of(bend));
                    assert!(turn.sweep_deg > 0.0 && turn.sweep_deg < 180.0);
                    assert!(turn.lead_nm > 0.0 && turn.follow_nm > 0.0);
                    assert!(miss_nm(&into, turn.centre, RADIUS_NM).abs() < 1e-3);
                    assert!(miss_nm(&out, turn.centre, RADIUS_NM).abs() < 1e-3);
                    let begins = turn.begin.distance_nm(turn.centre);
                    assert!((begins - RADIUS_NM).abs() < 1e-6);
                }
            }
        }
    }
}

#[test]
fn lines_that_go_the_same_way_have_no_corner() {
    let at = PLACES[0];
    let line = |course_deg| Shape::Line {
        through: at,
        course_deg,
    };
    assert_eq!(corner(at, &line(90.0), &line(90.2), 1.0), None);
}

#[test]
fn a_planned_turn_is_flown_with_the_bank_it_was_planned_for() {
    // At 45 degrees the pull to the side is that of gravity.
    let metres_s = libm::sqrt(9.806_65 * 1_852.0);
    let level_deg = turn_bank_deg(metres_s * 3_600.0 / 1_852.0, 1.0);
    assert!((level_deg - 45.0).abs() < 1e-3, "{level_deg}");
    let pace = Pace {
        airspeed_kt: 160.0,
        wind: Wind {
            from_deg: 40.0,
            kt: 20.0,
        },
        climb_ft_nm: 300.0,
        limit_deg: 25.0,
        turning: TURNING,
    };
    let bank_deg = turn_bank_deg(180.0, pace.radius_nm());
    assert!((bank_deg - TURNING.bank_deg).abs() < 1e-9, "{bank_deg}");
}
