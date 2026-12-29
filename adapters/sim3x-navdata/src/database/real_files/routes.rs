//! The departures and the arrivals of a real cycle for each of their runways, and how long an
//! airport takes to tell what it has.

use sim3x_avionics::navdata::PublishedRoute;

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
}
