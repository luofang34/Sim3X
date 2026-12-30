//! Where arrows stand on a stroke, and where a line takes their place.

use avionics_base::legs::Side;
use sim_glass::Rect;

use super::*;

const FROM: LatLon = LatLon {
    lat_deg: 39.13,
    lon_deg: -75.47,
};

/// A map on which a nautical mile is `px` long.
fn map(px: f64) -> MapProjection {
    MapProjection {
        lat_deg: FROM.lat_deg,
        lon_deg: FROM.lon_deg,
        zoom: MapProjection::zoom_for(FROM.lat_deg, METRES_PER_NM, px),
        up_true_deg: 0.0,
        rect: Rect::new(0.0, 0.0, 800.0, 800.0),
    }
}

fn straight(length_nm: f64) -> Segment {
    Segment::Line {
        from: FROM,
        course_deg: 60.0,
        length_nm,
    }
}

/// A turn of a mile's radius.
fn turn(sweep_deg: f64) -> Segment {
    Segment::Arc {
        centre: FROM,
        radius_nm: 1.0,
        turn: Side::Left,
        from_deg: 0.0,
        sweep_deg,
    }
}

fn arrows(phase: Phase, pieces: &[Segment]) -> Stroke<'_> {
    Stroke {
        mark: Mark::Arrows,
        phase,
        pieces,
    }
}

fn marks(map: &MapProjection, strokes: &[Stroke<'_>]) -> Vec<Mark> {
    laid(map, strokes).map(|laid| laid.mark).collect()
}

/// The arrow at the end of a hold lies between those of its two sides.
#[test]
fn arrows_go_round_a_turn_only_where_they_do_not_touch() {
    let half = [turn(180.0)];
    let round = [arrows(Phase::Active, &half)];
    let [length, base] = ARROW_PX;
    let narrowest = f64::from(length + base) / 2.0;
    assert_eq!(marks(&map(narrowest + 0.1), &round), [Mark::Arrows]);
    assert_eq!(marks(&map(narrowest - 0.1), &round), [Mark::Line]);
    // What lies straight between two turns goes with them, and the dots stay dots.
    let straight = [straight(4.0)];
    let between = Stroke {
        mark: Mark::Inbound,
        ..arrows(Phase::Active, &straight)
    };
    let dots = Stroke {
        mark: Mark::Dots,
        ..arrows(Phase::Ahead, &half)
    };
    let leg = [round[0], between, dots];
    assert_eq!(marks(&map(9.0), &leg), [Mark::Line, Mark::Line, Mark::Dots]);
}

/// There is no shape that could be lost.
#[test]
fn arrows_on_a_straight_way_stay_however_small_the_map() {
    for px in [5.0, 9.0, 200.0] {
        let way = [straight(30.0 / px)];
        let way = [arrows(Phase::Active, &way)];
        assert_eq!(marks(&map(px), &way), [Mark::Arrows], "{px}");
    }
}

/// A leg that is come to out of a turn begins with the rest of that, in its own colour. The
/// colours change between two arrows, however little is left of the turn.
#[test]
fn no_arrow_reaches_from_one_part_of_a_way_into_the_next() {
    let map = map(60.0);
    let [length, _] = ARROW_PX;
    let [step, _] = ARROW_STEP_PX;
    let mut lines = 0;
    for sweep_deg in 2..180 {
        let turn = [turn(f64::from(sweep_deg))];
        let stroke = [arrows(Phase::Ahead, &turn)];
        let part = laid(&map, &stroke).next().unwrap();
        let whole: f32 = lengths(&part.way).sum();
        if part.mark == Mark::Line {
            assert!(whole < step, "{whole}");
            lines += 1;
            continue;
        }
        let along = Along::inside(&part.way, step);
        assert!(along.first >= length / 2.0, "{whole}: {}", along.first);
        assert!(along.step >= step, "{whole}: {}", along.step);
        let mut stand = 0;
        along.each(|_| true, |_, _| stand += 1);
        let last = along.first + (stand - 1) as f32 * along.step;
        assert!(stand > 0 && whole - last >= length / 2.0, "{whole}: {last}");
    }
    assert!((1..20).contains(&lines), "{lines}");
}
