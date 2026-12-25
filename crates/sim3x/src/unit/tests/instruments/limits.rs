//! Where envelope protection has its marks on the roll scale.

use sim_glass::{Rgba8, Theme};

use super::super::painted::Shape;
use super::{Crew, full, hold_attitude, layout};

/// Where on the roll scale the bars of `colour` stand that lie across it, degrees right of
/// its zero, with the aircraft banked `roll_deg`.
fn across_the_scale(crew: &Crew, colour: Rgba8, roll_deg: f32) -> Vec<f32> {
    let centre = layout().centre;
    let mut marks = crew.painted();
    marks.retain(|mark| mark.colour == colour);
    let bars = marks.iter().filter(|mark| {
        let [a, b, c, _] = mark.at.as_slice() else {
            return false;
        };
        let [long, wide] = [(a, b), (b, c)].map(|(a, b)| (a.x - b.x).hypot(a.y - b.y));
        mark.shape == Shape::Filled && long.max(wide) > 30.0 && long.min(wide) > 4.0
    });
    let mut found: Vec<f32> = bars
        .map(|bar| (bar.middle().x - centre.x, centre.y - bar.middle().y))
        .filter(|(x, y)| (120.0..150.0).contains(&x.hypot(*y)))
        // The scale turns with the sky, against the bank.
        .map(|(x, y)| x.atan2(y).to_degrees() + roll_deg)
        .collect();
    found.sort_by(f32::total_cmp);
    found
}

fn stand_at(found: &[f32], bank_deg: f32) -> bool {
    let [left, right] = found else { return false };
    (left + bank_deg).abs() < 0.5 && (right - bank_deg).abs() < 0.5
}

/// Pages 286 and 287: it comes on at 45 degrees, and lets go 15 degrees below.
#[test]
fn the_limits_of_the_bank_are_green_at_45_degrees_and_yellow_at_30_while_it_pushes() {
    let mut crew = full();
    for (roll, green, yellow) in [
        (0.0_f32, Some(45.0), None),
        (35.0, Some(45.0), None),
        (-35.0, Some(45.0), None),
        (50.0, None, Some(30.0)),
        (0.0, Some(45.0), None),
        (-50.0, None, Some(30.0)),
    ] {
        hold_attitude(&mut crew, f64::from(roll), 3.0);
        for (colour, wanted) in [(Theme::GREEN, green), (Theme::YELLOW, yellow)] {
            let found = across_the_scale(&crew, colour, roll);
            let right = wanted.map_or(found.is_empty(), |deg| stand_at(&found, deg));
            assert!(right, "banked {roll}: {found:?} in {colour:?}");
        }
    }
}
