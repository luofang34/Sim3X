//! Only visible parts of a track use the map's stroke budget.

use super::visible_length;
use sim_glass::{Rect, pt};

#[test]
fn a_long_gap_counts_only_what_crosses_the_map() {
    let map = Rect::new(10.0, 10.0, 100.0, 50.0);
    let points = [
        pt(-10_000.0, 30.0),
        pt(10_000.0, 30.0),
        pt(10_000.0, 50.0),
        pt(60.0, 50.0),
    ];
    assert!((visible_length(map, &points) - 150.0).abs() < 0.01);
}
