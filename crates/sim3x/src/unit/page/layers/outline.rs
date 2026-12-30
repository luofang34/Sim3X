//! Outlines as they fall on the screen.

use sim_glass::{MapProjection, Point, Rect};

use avionics_base::earth::LatLon;

/// Outline points nearer than this to the last are left out, pixels.
const CLOSE_PX: f32 = 2.5;

/// Chain of places on the screen, without those too close together to tell apart.
pub(super) fn traced(map: &MapProjection, outline: &[LatLon]) -> Vec<Point> {
    let mut points: Vec<Point> = Vec::new();
    for at in outline {
        let next = map.project(at.lat_deg, at.lon_deg);
        let apart = points
            .last()
            .is_none_or(|last| (last.x - next.x).hypot(last.y - next.y) > CLOSE_PX);
        if apart {
            points.push(next);
        }
    }
    points
}

/// Whether any of `points` may show in `rect`.
pub(super) fn may_show(points: &[Point], rect: Rect) -> bool {
    let span = |get: fn(&Point) -> f32| {
        points
            .iter()
            .map(get)
            .fold([f32::INFINITY, f32::NEG_INFINITY], |[low, high], v| {
                [low.min(v), high.max(v)]
            })
    };
    let ([x0, x1], [y0, y1]) = (span(|p| p.x), span(|p| p.y));
    x1 >= rect.x && x0 <= rect.right() && y1 >= rect.y && y0 <= rect.bottom()
}
