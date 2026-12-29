//! Whether satellites that stand somewhere can check each other.

use core::iter::once;

use super::*;
use crate::satellites::integrity::{LEAST_FOUND, Sight, is_enough, protected_nm};

const OVERHEAD: Sight = Sight {
    azimuth_deg: 0.0,
    elevation_deg: 90.0,
};

/// So many satellites all round, so many degrees high, and one overhead.
fn crown(count: u8, elevation_deg: f32) -> impl Iterator<Item = Sight> + Clone {
    let round = (0..count).map(move |nth| Sight {
        azimuth_deg: f32::from(nth) * 360.0 / f32::from(count),
        elevation_deg,
    });
    once(OVERHEAD).chain(round)
}

/// What can be worked out by hand. An error of one of `n` satellites round the place moves it by
/// 2 / (n cos e) of itself, and 1 - 3 / n of its square is seen; the one overhead moves it nowhere.
/// The error with which the unit reckons is 12 metres.
#[test]
fn a_crown_of_satellites_protects_as_far_as_its_height_lets_it() {
    for count in 4..=14_u8 {
        let round = f64::from(count);
        let least = LEAST_FOUND[usize::from(count) - 4];
        for elevation_deg in [10.0_f32, 45.0, 60.0, 80.0] {
            let level = f64::from(elevation_deg).to_radians().cos();
            let slope = 2.0 / (round * level) / (1.0 - 3.0 / round).sqrt();
            let expected_nm = slope * least * 12.0 / 1_852.0;
            let worked_out = protected_nm(crown(count, elevation_deg)).unwrap();
            assert!(
                (worked_out / expected_nm - 1.0).abs() < 1e-4,
                "{count} at {elevation_deg}: {worked_out} and {expected_nm}"
            );
        }
    }
    // With four of them at 60 degrees the slope is two.
    let radius = protected_nm(crown(4, 60.0)).unwrap();
    assert!((radius - 0.0917).abs() < 1e-4, "{radius}");
}

/// 190-02046-01 Rev. A, appendix D.
#[test]
fn fewer_than_five_check_nothing() {
    assert_eq!(protected_nm(crown(3, 45.0)), None);
    assert!(protected_nm(crown(4, 45.0)).is_some());
}

/// 190-02046-01 Rev. A, appendix D: 0.3 miles.
#[test]
fn an_approach_wants_the_place_protected_to_three_tenths_of_a_mile() {
    for (elevation_deg, enough) in [(81.0, true), (81.5, false)] {
        let radius = protected_nm(crown(4, elevation_deg)).unwrap();
        assert!((0.29..0.32).contains(&radius), "{radius}");
        assert_eq!(is_enough(crown(4, elevation_deg)), enough, "{radius}");
    }
}

/// How far an error of one in the distance to satellite `wrong` moves the place that fits all
/// distances best, for each that is left to see of it. The place and the clock are looked for in
/// small steps down the squares of what is left.
fn slope(seen: &[Sight], wrong: usize) -> f64 {
    let ways: Vec<[f64; 4]> = seen
        .iter()
        .map(|sight| {
            let [azimuth, elevation] =
                [sight.azimuth_deg, sight.elevation_deg].map(|deg| f64::from(deg).to_radians());
            let level = elevation.cos();
            [
                level * azimuth.sin(),
                level * azimuth.cos(),
                elevation.sin(),
                1.0,
            ]
        })
        .collect();
    let mut found = [0.0_f64; 4];
    let left = |found: &[f64; 4]| -> Vec<f64> {
        let told = |way: &[f64; 4]| -> f64 { way.iter().zip(found).map(|(a, b)| a * b).sum() };
        let error = |nth: usize| if nth == wrong { 1.0 } else { 0.0 };
        let ways = ways.iter().enumerate();
        ways.map(|(nth, way)| error(nth) - told(way)).collect()
    };
    for _ in 0..20_000 {
        let rest = left(&found);
        for (part, value) in found.iter_mut().enumerate() {
            let down: f64 = ways
                .iter()
                .zip(&rest)
                .map(|(way, rest)| way[part] * rest)
                .sum();
            *value += down / (2.0 * seen.len() as f64);
        }
    }
    let shown: f64 = left(&found).iter().map(|rest| rest * rest).sum();
    found[0].hypot(found[1]) / shown.sqrt()
}

/// Satellites that stand anyhow, tried against the plainest way to find a place.
#[test]
fn the_satellite_with_the_steepest_slope_decides() {
    let at = |azimuth_deg, elevation_deg| Sight {
        azimuth_deg,
        elevation_deg,
    };
    let anyhow = [
        at(20.0, 15.0),
        at(75.0, 50.0),
        at(140.0, 70.0),
        at(200.0, 25.0),
        at(230.0, 40.0),
        at(310.0, 10.0),
    ];
    let slopes = (0..anyhow.len()).map(|nth| slope(&anyhow, nth));
    let slopes: Vec<_> = slopes.collect();
    let steepest = slopes.iter().copied().fold(0.0, f64::max);
    assert!(steepest > 1.2 * slopes[anyhow.len() - 1], "{slopes:?}");
    let expected_nm = steepest * LEAST_FOUND[1] * 12.0 / 1_852.0;
    let worked_out = protected_nm(anyhow.into_iter()).unwrap();
    assert!(
        (worked_out / expected_nm - 1.0).abs() < 1e-3,
        "{worked_out} and {expected_nm}, {slopes:?}"
    );
}

#[test]
fn an_error_that_nothing_else_can_show_leaves_the_place_unprotected() {
    let at = |azimuth_deg, elevation_deg| Sight {
        azimuth_deg,
        elevation_deg,
    };
    let in_a_plane = [
        at(90.0, 20.0),
        at(90.0, 60.0),
        at(270.0, 30.0),
        at(270.0, 70.0),
    ];
    // Of all five only the one in the north tells how far north the place is.
    let alone = in_a_plane.into_iter().chain(once(at(0.0, 40.0)));
    assert_eq!(protected_nm(alone.clone()), None);
    assert!(protected_nm(alone.chain(once(at(180.0, 40.0)))).is_some());
    // And without it nobody does.
    assert_eq!(
        protected_nm(in_a_plane.into_iter().chain(once(OVERHEAD))),
        None
    );
}

/// The share of the sum of `freedom` squares of normal numbers that stays below `x`.
fn below(freedom: u32, x: f64) -> f64 {
    let half = f64::from(freedom) / 2.0;
    // The gamma function of half + 1.
    let mut gamma = if freedom.is_multiple_of(2) {
        1.0
    } else {
        core::f64::consts::PI.sqrt()
    };
    let mut at = if freedom.is_multiple_of(2) { 1.0 } else { 0.5 };
    while at < half + 0.75 {
        gamma *= at;
        at += 1.0;
    }
    let (mut part, mut sum, mut next) = (1.0, 1.0, half);
    while part > sum * 1e-17 {
        next += 1.0;
        part *= x / 2.0 / next;
        sum += part;
    }
    (x / 2.0).powf(half) * (-x / 2.0).exp() / gamma * sum
}

/// The numbers of the table are the errors that stay hidden once in 1,000 times.
#[test]
fn the_least_errors_that_are_found_go_with_both_probabilities() {
    for (nth, least) in LEAST_FOUND.into_iter().enumerate() {
        let freedom = nth as u32 + 1;
        let [mut low, mut high] = [0.0, 100.0];
        for _ in 0..60 {
            let middle = (low + high) / 2.0;
            if 1.0 - below(freedom, middle) > 1.0 / 15_000.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        // An error adds the weight of a number that is spread like the counts of rare events.
        let mean = least * least / 2.0;
        let (mut weight, mut hidden) = ((-mean).exp(), 0.0);
        for more in 0..200_u32 {
            hidden += weight * below(freedom + 2 * more, low);
            weight *= mean / f64::from(more + 1);
        }
        assert!((hidden - 1e-3).abs() < 1e-6, "{freedom}: {hidden}");
    }
}
