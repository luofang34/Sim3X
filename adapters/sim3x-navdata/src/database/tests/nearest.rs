//! The nearest airports a pilot's criteria admit.

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{
    Airport, AirportCriteria, NEAREST_NM, NavDb, NavPoint, PointKind, Surface, WantedSurface,
};

use crate::fixtures::{Waypoint, waypoint_pack};
use crate::{Parts, Sim3xNavDb};

/// No airport is near this place in the Atlantic.
const OCEAN: LatLon = LatLon::new(33.0, -45.0);
const PRIVATE: u32 = 1 << 6;
const FUEL: u32 = 1 << 2;
const AIRPORT: u8 = 0;
const HELIPORT: u8 = 10;

/// The database of made-up places around [`OCEAN`]: identifier, kind, flags, distance.
fn at_sea(places: &[(String, u8, u32, f64)]) -> Sim3xNavDb {
    let waypoints: Vec<Waypoint> = (0_u32..)
        .zip(places)
        .map(|(n, (ident, kind, flags, nm))| {
            let at = OCEAN.moved(f64::from(n * 37 % 360), *nm);
            let at = [at.lat_deg, at.lon_deg];
            Waypoint(ident, *kind, "XX", "Reef - Atlantis", at, *flags, 50)
        })
        .collect();
    let parts = Parts {
        waypoints: Some(waypoint_pack(&waypoints, None)),
        ..Parts::default()
    };
    Sim3xNavDb::new(parts).expect("the pack is sound")
}

fn idents(airports: &[Airport]) -> Vec<&str> {
    let points = airports.iter().map(|airport| &airport.point);
    points.map(|point| point.ident.as_str()).collect()
}

#[test]
fn an_airport_is_found_behind_any_number_of_unsuitable_ones() {
    let mut places: Vec<_> = (0_u32..1_000)
        .map(|n| {
            let kind = if n % 2 == 0 { AIRPORT } else { HELIPORT };
            let nm = 1.0 + f64::from(n) * 0.1;
            (format!("X{n:03}"), kind, PRIVATE, nm)
        })
        .collect();
    let public = [("NEAR", 150.0), ("LAST", 199.9), ("PAST", 200.1)];
    places.extend(public.map(|(ident, nm)| (ident.to_owned(), AIRPORT, FUEL, nm)));
    let db = at_sea(&places);
    let any = AirportCriteria::default();
    assert_eq!(
        idents(&db.nearest_airports(OCEAN, &any, 15)),
        ["NEAR", "LAST"]
    );
    assert_eq!(idents(&db.nearest_airports(OCEAN, &any, 1)), ["NEAR"]);
    let private = AirportCriteria {
        private: true,
        ..any
    };
    let found = db.nearest_airports(OCEAN, &private, 3);
    assert_eq!(idents(&found), ["X000", "X002", "X004"]);
    let all = AirportCriteria {
        heliports: true,
        ..private
    };
    let found = db.nearest_airports(OCEAN, &all, 3);
    assert_eq!(idents(&found), ["X000", "X001", "X002"]);
    assert_eq!(db.nearest_airports(OCEAN, &all, usize::MAX).len(), 1_002);
}

#[test]
fn no_airport_is_near_in_the_middle_of_an_ocean() {
    let any = AirportCriteria {
        private: true,
        heliports: true,
        ..AirportCriteria::default()
    };
    let db = at_sea(&[("PAST".to_owned(), AIRPORT, FUEL, 200.1)]);
    assert!(db.nearest_airports(OCEAN, &any, 15).is_empty());
}

#[test]
fn the_nearest_airports_are_those_that_measuring_every_airport_gives() {
    let db = Sim3xNavDb::new(Parts::default()).expect("airports need no files");
    let every: Vec<Airport> = db
        .airports
        .records()
        .iter()
        .filter_map(|record| db.airport(&record.ids.primary.to_string()))
        .filter(|airport| airport.point.longest_runway_ft.is_some())
        .collect();
    let long = AirportCriteria {
        surface: WantedSurface::HardOnly,
        runway_ft: 8_000.0,
        ..AirportCriteria::default()
    };
    let places = [
        ("Dallas", LatLon::new(32.897, -97.038)),
        ("Wilmington", LatLon::new(39.679, -75.607)),
        ("Nome", LatLon::new(64.512, -165.445)),
        ("Fiji, at 180 degrees", LatLon::new(-17.0, 179.95)),
        ("the ocean", OCEAN),
    ];
    for (place, here) in places {
        for criteria in [AirportCriteria::default(), long] {
            let mut near: Vec<(f64, &Airport)> = every
                .iter()
                .map(|airport| (airport.point.at.distance_nm(here), airport))
                .filter(|(nm, airport)| *nm <= NEAREST_NM && criteria.admit(airport))
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let near: Vec<&str> = near.iter().map(|(_, a)| a.point.ident.as_str()).collect();
            for limit in [15, usize::MAX] {
                let found = db.nearest_airports(here, &criteria, limit);
                let wanted = &near[..limit.min(near.len())];
                assert_eq!(idents(&found), wanted, "{limit} at {place}: {criteria:?}");
            }
        }
    }
}

#[test]
fn a_field_with_nothing_but_a_length_is_told_to_a_glide_only() {
    const HARD_SURFACE: u32 = 1 << 1;
    let db = at_sea(&[
        ("XHRD".to_owned(), AIRPORT, PRIVATE | HARD_SURFACE, 5.0),
        ("XSFT".to_owned(), AIRPORT, PRIVATE, 3.0),
        ("PAST".to_owned(), AIRPORT, PRIVATE, 17.1),
    ]);
    assert!(db.airports_within(OCEAN, 17.0).is_empty());
    let found = db.landings_within(OCEAN, 17.0);
    let idents: Vec<&str> = found.iter().map(|field| field.ident.as_str()).collect();
    assert_eq!(idents, ["XSFT", "XHRD"]);
    for field in &found {
        assert_eq!(field.longest_runway_ft, Some(5_000.0));
        assert_eq!(field.elevation_ft, None);
        assert!(db.airport(&field.ident).unwrap().runways.is_empty());
    }
    assert_eq!(db.surface("XHRD"), Surface::Hard);
    assert_ne!(db.surface("XSFT"), Surface::Hard);
}

#[test]
fn the_airports_within_a_distance_are_all_that_have_a_runway() {
    let db = Sim3xNavDb::new(Parts::default()).expect("airports need no files");
    for (here, reach_nm) in [
        (LatLon::new(32.897, -97.038), 17.0),
        (LatLon::new(34.0, -118.0), 60.0),
        (OCEAN, 60.0),
    ] {
        let every = db.nearest(PointKind::Airport, here, usize::MAX);
        let near = |point: &&NavPoint| point.at.distance_nm(here) <= reach_nm;
        let near: Vec<NavPoint> = every.iter().filter(near).cloned().collect();
        assert_eq!(db.airports_within(here, reach_nm), near, "{here:?}");
        assert_eq!(near.is_empty(), here == OCEAN);
    }
}
