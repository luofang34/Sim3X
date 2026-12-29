//! The departures and the arrivals of a real cycle for each of their runways, and how long an
//! airport takes to tell what it has.

use sim3x_avionics::navdata::{ProcedureHead, PublishedRoute};

use super::*;

/// The longest names that a small unit has room for: of a procedure, and of a fix or a runway.
const KEY_PLACES: usize = 12;
const IDENT_PLACES: usize = 8;

#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn every_route_has_legs_for_each_of_its_runways() {
    let db = open();
    let (mut looked_at, mut wrong) = (0_u32, BTreeSet::new());
    for airport in db.airports.records() {
        let ident = airport.ids.primary.to_string();
        for route in db.routes(&ident) {
            let runways = route.runways.iter().map(|runway| Some(runway.as_str()));
            let all = route.runways.is_empty().then_some(None);
            for runway in runways.chain(all) {
                let key = PublishedRoute::key(&route.ident, runway);
                looked_at = looked_at.wrapping_add(1);
                let is_there = db.procedure_head(&ident, &key).is_some();
                let transition = route.transitions.first().map(String::as_str);
                if !is_there || db.procedure(&ident, &key, transition).is_empty() {
                    wrong.insert(format!("{ident} {key}"));
                }
                if key.len() > KEY_PLACES + 1 || runway.is_some_and(|it| it.len() > IDENT_PLACES) {
                    wrong.insert(format!("{ident} {key} is too long"));
                }
            }
            let mut fixes = route.transitions.iter();
            if fixes.any(|it| it.len() > IDENT_PLACES) {
                wrong.insert(format!("{ident} {} has a long name", route.ident));
            }
        }
        for head in db.procedures(&ident) {
            if head.kind == ProcedureKind::Approach && head.key.len() > KEY_PLACES {
                wrong.insert(format!("{ident} {} is too long", head.key));
            }
        }
    }
    tracing::info!(looked_at, "ways");
    assert!(looked_at > 1_000);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An entry of the list names one runway, several, or none where it is for all.
#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn an_entry_of_the_list_is_true_for_each_of_its_runways() {
    let db = open();
    let (mut shared, mut untrue) = (0_u32, BTreeSet::new());
    for airport in db.airports.records() {
        let ident = airport.ids.primary.to_string();
        let routes = db.routes(&ident);
        let heads = db.procedures(&ident);
        for route in &routes {
            let of_route =
                |head: &&ProcedureHead| PublishedRoute::parts(&head.key).0 == route.ident;
            for head in heads.iter().filter(of_route) {
                let named = head.title.split_once(" RW ").map(|(_, names)| names);
                let is_named = |runway: &&String| {
                    let runway = runway.trim_start_matches("RW").trim_end_matches('B');
                    named.is_none_or(|names| names.split(", ").any(|name| name == runway))
                };
                let runways: Vec<_> = route.runways.iter().filter(is_named).collect();
                if runways.len() < 2 {
                    continue;
                }
                shared = shared.wrapping_add(1);
                let entry = db.procedure(&ident, &head.key, None);
                for runway in runways {
                    let own = PublishedRoute::key(&route.ident, Some(runway));
                    if db.procedure(&ident, &own, None) != entry {
                        untrue.insert(format!("{ident} {}", head.title));
                    }
                }
            }
        }
    }
    tracing::info!(shared, untrue = untrue.len(), "entries for several runways");
    assert!(shared > 100);
    assert!(untrue.is_empty(), "{untrue:#?}");
}

/// What a unit asks when the crew comes to an airport.
#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn the_busiest_airports_tell_quickly_what_they_have() {
    let db = open();
    for ident in ["KORD", "KDFW", "KLAX", "KATL", "KDEN", "KILG"] {
        let start = Instant::now();
        let heads = db.procedures(ident);
        let listed = start.elapsed();
        let routes = db.routes(ident);
        let routed = start.elapsed();
        let channels = heads
            .iter()
            .filter_map(|head| db.satellite_channel(ident, &head.key));
        let channels = channels.count();
        tracing::info!(
            "{ident}: {} procedures in {listed:.1?}, {} routes by {routed:.1?}, {channels} channels by {:.1?}",
            heads.len(),
            routes.len(),
            start.elapsed(),
        );
        assert!(!heads.is_empty() && !routes.is_empty() && channels > 0);
    }
    let start = Instant::now();
    let near = db.nearest(PointKind::Airport, DALLAS, 25).into_iter();
    let heads: usize = near.map(|point| db.procedures(&point.ident).len()).sum();
    tracing::info!(
        "the 25 airports nearest to Dallas: {heads} procedures in {:.1?}",
        start.elapsed()
    );
}
