//! What an emergency glide finds in a real cycle.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sim3x_avionics::Suite;
use sim3x_avionics::demo::Flier;

use super::*;

/// Works a glide out over real airports and obstacles, and says how long the step takes in
/// which the avionics look around.
#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn a_glide_over_a_real_city_ends_on_a_long_runway() {
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked);
    let ground = move |_: LatLon| {
        counted.fetch_add(1, Ordering::Relaxed);
        Some(500.0)
    };
    let db = Sim3xNavDb::from_parts_that_read(Parts::find(&directories()).with_terrain(ground));
    let mut flier = Flier::touring();
    flier.fly(1.0);
    let los_angeles = LatLon::new(33.95, -118.2);
    for (what, at) in [("Dallas", DALLAS), ("Los Angeles", los_angeles)] {
        let mut sensed = flier.suite.sensed.clone();
        let fix = sensed.gps.as_mut().expect("a position");
        (fix.at, fix.altitude_ft) = (at, 12_000.0);
        let mut suite = Suite::new(flier.suite.aircraft.clone());
        let mut step = || {
            let (before, start) = (asked.load(Ordering::Relaxed), Instant::now());
            suite.step(sensed.clone(), 0.05, &db);
            (start.elapsed(), asked.load(Ordering::Relaxed) - before)
        };
        let (looked, heights) = step();
        let (between, _) = step();
        let glide = &suite.glide;
        let reach = glide.ring.iter().map(|end| end.distance_nm(at));
        let near = db.airports_within(at, reach.fold(0.0, f64::max));
        let best = glide.best.as_ref().map(|best| best.ident.as_str());
        tracing::info!(best, runway = ?glide.runway, near = near.len(), heights, "{what}");
        tracing::info!("{what}: {looked:.1?} with a look around, {between:.1?} without");
        let runway = glide.runway.as_ref().expect("a runway in reach");
        assert!(
            runway.hard == Some(true) && runway.length_ft > 10_000.0,
            "{runway:?}"
        );
    }
}

/// Looks for the best airport of a glide at places half a degree apart over the lower 48
/// states, from as high as takes the aircraft 17 miles and once around.
#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn fields_that_are_not_surveyed_help_where_there_is_no_other() {
    const REACH_NM: f64 = 17.0;
    let parts = Parts::find(&directories()).with_terrain(|_: LatLon| Some(0.0));
    // The real ones stand on real hills, far above this flat ground.
    let parts = Parts {
        obstacles: None,
        ..parts
    };
    let db = Sim3xNavDb::from_parts_that_read(parts);
    let mut flier = Flier::touring();
    flier.fly(1.0);
    let (mut without, mut fields, mut helped, mut hard) = (0, 0, 0, 0);
    for (south, west) in (0..46).flat_map(|south| (0..110).map(move |west| (south, west))) {
        let at = LatLon::new(
            26.0 + f64::from(south) * 0.5,
            -124.0 + f64::from(west) * 0.5,
        );
        let surveyed = db.airports_within(at, REACH_NM);
        let near = db.landings_within(at, REACH_NM);
        // One that lies high may be out of reach.
        let low = |field: &NavPoint| field.elevation_ft.is_some_and(|ft| ft < 500.0);
        let long = |field: &NavPoint| {
            field.elevation_ft.is_none() && field.longest_runway_ft.is_some_and(|ft| ft >= 1_500.0)
        };
        if surveyed.is_empty() {
            without += usize::from(!db.landings_within(at, 60.0).is_empty());
            fields += usize::from(near.iter().any(long));
        }
        let mut sensed = flier.suite.sensed.clone();
        let fix = sensed.gps.as_mut().expect("a position");
        (fix.at, fix.altitude_ft) = (at, 13_000.0);
        let mut suite = Suite::new(flier.suite.aircraft.clone());
        suite.step(sensed, 0.05, &db);
        let Some(best) = &suite.glide.best else {
            assert!(!near.iter().any(long), "nothing at {at:?}");
            continue;
        };
        let known = db.airport(&best.ident).expect("the airport");
        let known = !known.runways.is_empty();
        let passed = surveyed.iter().any(low) && !known;
        assert!(!passed, "{} at {at:?}", best.ident);
        let runway = suite.glide.runway.as_ref().expect("a runway");
        helped += usize::from(!known);
        hard += usize::from(!known && runway.hard == Some(true));
    }
    tracing::info!(
        without,
        fields,
        helped,
        hard,
        "fields that are not surveyed"
    );
    assert!(helped >= fields && fields > 100);
}
