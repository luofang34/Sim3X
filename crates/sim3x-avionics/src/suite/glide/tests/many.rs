//! The choice among many airports.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::landing::head_wind_kt;
use super::super::{Glide, Known, Performance, Reach, STEP_NM, Start};
use super::{LOOKS_S, best, high};
use crate::aircraft::GlideLimits;
use crate::demo::{FIELD, Flier, World, point};
use crate::earth::LatLon;
use crate::navdata::{Airport, NavDb, PointKind, Runway, RunwayLights, RunwaySurface, Site, Usage};
use crate::sensed::Metar;
use crate::suite::flight::Wind;

/// An airport at `at` with one runway of this length and surface.
fn airport(ident: &str, at: LatLon, (length_ft, surface): (f64, RunwaySurface)) -> Airport {
    let mut airport = World::default().airport("KTST").expect("the airport");
    airport.point = point(ident, PointKind::Airport, 0.0, 0.0);
    airport.point.at = at;
    airport.point.longest_runway_ft = Some(length_ft);
    airport.runways.truncate(1);
    for runway in &mut airport.runways {
        (runway.length_ft, runway.surface) = (length_ft, surface);
    }
    airport
}

/// Ten each of heliports, of seaplane bases, of runways of water, of airports of whose
/// runways nothing is known, and of strips of grass, all within 4 miles of `here`.
fn small(here: LatLon) -> Vec<Airport> {
    let field = |n: u32| {
        let at = here.moved(f64::from(n) * 37.0, 0.5 + f64::from(n) * 0.07);
        let surface = match n % 5 {
            2 => RunwaySurface::Water,
            4 => RunwaySurface::Turf,
            _ => RunwaySurface::Hard,
        };
        let mut field = airport(&format!("X{n:02}"), at, (9_000.0, surface));
        match n % 5 {
            0 => field.site = Site::Heliport,
            1 => field.site = Site::Water,
            3 => {
                field.runways.clear();
                field.point.longest_runway_ft = None;
            }
            _ => {}
        }
        field
    };
    (0..50).map(field).collect()
}

/// A flier 40 miles west of the airport among `fields`, who has looked around.
fn among(fields: impl Fn(LatLon) -> Vec<Airport>) -> Flier {
    let mut flier = high(40.0, 5_000.0, 360.0);
    flier.world.fields = fields(flier.at);
    flier.fly(LOOKS_S);
    flier
}

#[test]
fn a_paved_runway_is_found_behind_any_number_of_small_fields() {
    let paved = |here: LatLon| {
        airport(
            "KPAV",
            here.moved(20.0, 5.0),
            (3_000.0, RunwaySurface::Hard),
        )
    };
    let flier = among(|here| small(here).into_iter().chain([paved(here)]).collect());
    assert_eq!(best(&flier), Some("KPAV"));
    // Without it the grass is better than nothing.
    let flier = among(small);
    let grass = best(&flier).expect("a strip of grass");
    assert_eq!(grass[1..].parse::<u32>().unwrap() % 5, 4, "{grass}");
}

#[test]
fn no_airport_is_best_where_none_in_reach_has_a_runway_for_wheels() {
    let flier = among(|here| {
        let mut fields = small(here);
        fields.retain(|field| {
            field
                .runways
                .iter()
                .all(|r| r.surface != RunwaySurface::Turf)
        });
        let far = here.moved(20.0, 30.0);
        fields.push(airport("KFAH", far, (9_000.0, RunwaySurface::Hard)));
        fields
    });
    assert_eq!(flier.suite.glide.best, None);
    assert_eq!(flier.suite.glide.runway, None);
    assert!(!flier.suite.glide.ring.is_empty());
}

#[test]
fn of_two_that_are_alike_the_nearer_is_the_best() {
    let two = |here: LatLon| {
        let at = |ident, nm| airport(ident, here.moved(0.0, nm), (4_000.0, RunwaySurface::Hard));
        [at("KNEA", 2.0), at("KFAH", 3.0)].into()
    };
    assert_eq!(best(&among(two)), Some("KNEA"));
}

/// An airport `nm` north of `here` of which nothing but the place and the length of its
/// longest runway is known.
fn bare(ident: &str, here: LatLon, nm: f64, length_ft: f64) -> Airport {
    let at = here.moved(0.0, nm);
    let mut field = airport(ident, at, (length_ft, RunwaySurface::Unknown));
    field.runways.clear();
    field.point.elevation_ft = None;
    field
}

#[test]
fn a_field_of_which_only_a_length_is_known_is_the_last_resort() {
    let two = |here| {
        [
            bare("BIGG", here, 3.0, 9_000.0),
            bare("TINY", here, 1.0, 1_800.0),
        ]
    };
    let flier = among(|here| two(here).into());
    assert_eq!(best(&flier), Some("BIGG"));
    let glide = &flier.suite.glide;
    let runway = glide.runway.clone().unwrap();
    assert_eq!(
        (runway.ident, runway.width_ft, runway.hard),
        (None, None, None)
    );
    assert!((runway.length_ft - 9_000.0).abs() < 1e-9);
    // Nobody is told a height that the database has not.
    assert_eq!(glide.best.as_ref().unwrap().elevation_ft, None);

    // The worst field with a runway of its own comes before it: short, of an unknown surface,
    // only just reached, and in fog.
    let far = flier.suite.glide.ring[0].distance_nm(flier.at);
    let mut flier = high(40.0, 5_000.0, 360.0);
    let here = flier.at;
    let poor = (900.0, RunwaySurface::Unknown);
    let poor = airport("POOR", here.moved(0.0, far - 0.5), poor);
    flier.world.fields = two(here).into_iter().chain([poor]).collect();
    let mut weather = Flier::touring().weather.unwrap();
    weather.metars.truncate(1);
    for report in &mut weather.metars {
        report.ident = "POOR".into();
        report.visibility_sm = Some(0.5);
    }
    flier.weather = Some(weather);
    flier.fly(LOOKS_S);
    assert_eq!(best(&flier), Some("POOR"));
}

#[test]
fn the_ground_tells_how_high_a_field_lies_that_the_database_does_not() {
    let field = |here| [bare("BARE", here, 5.0, 3_000.0)].into();
    assert_eq!(best(&among(field)), Some("BARE"));
    // Nobody knows how high the ground is there.
    let mut flier = high(40.0, 5_000.0, 360.0);
    let at = flier.at.moved(0.0, 5.0);
    flier.world.fields = field(flier.at);
    flier.world.uncharted = [(at, 0.2)].into();
    flier.fly(LOOKS_S);
    assert_eq!(best(&flier), None);
    // The longer runway lies on a ridge: once that is high, no height for a circuit is left.
    let mut flier = Flier::at(90.0, 8.0, 90.0);
    flier.altitude_ft = 5_000.0;
    let ahead = |ident, nm, length_ft| {
        let mut field = bare(ident, FIELD, 0.0, length_ft);
        field.point.at = FIELD.moved(90.0, nm);
        field
    };
    flier.world.fields = [ahead("RIDG", 11.0, 9_000.0), ahead("VALE", 9.0, 3_000.0)].into();
    let mut from = |ridge_ft| {
        flier.world.ridge_ft = ridge_ft;
        flier.fly(LOOKS_S);
        best(&flier).map(String::from)
    };
    assert_eq!(from(0.0).as_deref(), Some("RIDG"));
    assert_eq!(from(2_200.0).as_deref(), Some("VALE"));
}

#[test]
fn a_field_whose_identifier_leads_to_an_airport_elsewhere_is_left_out() {
    let mut flier = high(40.0, 5_000.0, 360.0);
    let mut near = point("KFAR", PointKind::Airport, 0.0, 0.0);
    near.at = flier.at.moved(0.0, 3.0);
    let far = airport("KFAR", FIELD, (9_000.0, RunwaySurface::Hard));
    (flier.world.more, flier.world.fields) = ([near].into(), [far].into());
    flier.fly(LOOKS_S);
    assert_eq!(best(&flier), None);
}

/// A number from 0 to 1 that looks like chance.
fn chance(seed: u32) -> f64 {
    let mixed = seed.wrapping_mul(2_654_435_761);
    f64::from((mixed ^ (mixed >> 15)).wrapping_mul(2_246_822_519) >> 8) / f64::from(1 << 24)
}

/// The country, and three hundred more airports of every kind within 45 miles.
fn crowded() -> World {
    let mut world = World::country();
    let field = |n: u32| {
        let of = |what: u32| chance(n * 8 + what);
        let at = FIELD.moved(of(0) * 360.0, of(1) * 45.0);
        let surface = match (of(2) * 5.0) as u32 {
            0 | 1 => RunwaySurface::Hard,
            2 => RunwaySurface::Gravel,
            3 => RunwaySurface::Water,
            _ => RunwaySurface::Turf,
        };
        let length_ft = 1_500.0 + libm::floor(of(3) * 12.0) * 500.0;
        let mut field = airport(&format!("X{n:03}"), at, (length_ft, surface));
        if of(4) < 0.2 {
            field.site = Site::Heliport;
        }
        if of(5) < 0.3 {
            field.usage = Usage::Private;
        }
        for runway in &mut field.runways {
            runway.lights = if of(6) < 0.4 {
                RunwayLights::None
            } else {
                RunwayLights::FullTime
            };
        }
        field
    };
    world.fields = (0..300).map(field).collect();
    world
}

/// The least runway and the greatest gust of the aircraft among them.
const LEAST_FT: f64 = 2_600.0;
const GUSTS_KT: f64 = 25.0;

/// What the guide has an airport chosen by, what counts most first, and last that it is
/// near.
type Rank = ([bool; 7], f64, f64, f64);

/// The rank of `airport` for a glide from `start`, worked out without a bound on how far
/// away it is.
fn rank(start: Start, known: Known<'_>, airport: &Airport) -> Option<Rank> {
    let nm = start.at.distance_nm(airport.point.at);
    let course = start.at.course_deg(airport.point.at);
    let reached = Reach::of(start, known).toward(course) + STEP_NM >= nm;
    let arrival =
        start.altitude_after(known.glides, course, nm) - start.turn_costs_ft(known.glides, course);
    let above = arrival - airport.point.elevation_ft.unwrap();
    if !reached || above <= 0.0 || airport.site != Site::Land {
        return None;
    }
    let report = known
        .reports
        .iter()
        .find(|r| r.ident == airport.point.ident);
    let seen = report.is_none_or(|r| r.ceiling_ft.is_none_or(|ft| ft >= 1_000.0));
    let calm = report.is_none_or(|r| r.gust_kt.is_none_or(|kt| kt <= GUSTS_KT));
    let public = airport.usage != Usage::Private;
    let of = |runway: &Runway| {
        let winds = runway.ends.iter().map(|end| head_wind_kt(end, start.wind));
        let head = winds.fold(0.0, f64::max);
        (runway.surface.is_hard(), runway.length_ft, head)
    };
    let dry = airport
        .runways
        .iter()
        .filter(|r| r.surface != RunwaySurface::Water);
    let runway = dry.max_by(|a, b| of(a).partial_cmp(&of(b)).unwrap())?;
    let (hard, length, head) = of(runway);
    let long = length >= LEAST_FT;
    let lit = runway.lights != RunwayLights::None || (seen && !known.dark);
    let marks = [seen, lit, public, long, calm, above >= 1_000.0, hard];
    Some((marks, length, head, -nm))
}

#[test]
fn the_best_airport_is_the_one_that_weighing_every_airport_gives() {
    let world = crowded();
    let mut every = world.fields.clone();
    let country = world.nearest(PointKind::Airport, FIELD, usize::MAX);
    let country = country.iter().filter(|point| !point.ident.starts_with('X'));
    every.extend(country.map(|point| world.airport(&point.ident).unwrap()));
    let flier = Flier::touring();
    let any = flier.weather.as_ref().unwrap().metars[0].clone();
    let low = every.iter().enumerate().filter(|(n, _)| n % 3 != 1);
    let low = low.map(|(n, airport)| Metar {
        ident: airport.point.ident.clone(),
        ceiling_ft: (n % 3 == 0).then_some(400.0),
        gust_kt: (n % 3 == 2).then_some(20.0 + (n % 10) as f64),
        visibility_sm: None,
        wind_deg: None,
        ..any.clone()
    });
    let low: Vec<Metar> = low.collect();
    let known = Known {
        glides: Performance::of(&flier.suite.aircraft),
        limits: GlideLimits {
            least_runway_ft: Some(LEAST_FT),
            greatest_gust_kt: Some(GUSTS_KT),
            paved_only: false,
        },
        dark: false,
        db: &world,
        reports: &low,
    };
    let (mut behind_many, mut answers) = (0, Vec::<Option<String>>::new());
    for (n, altitude_ft) in (0..12).flat_map(|n| [1_500.0, 4_000.0, 9_000.0].map(|ft| (n, ft))) {
        let known = Known {
            dark: n % 2 == 1,
            ..known
        };
        let start = Start {
            at: FIELD.moved(f64::from(n) * 30.0, f64::from(n) * 3.0),
            altitude_ft,
            track_deg: f64::from(n) * 77.0,
            wind: Some(Wind {
                toward_north_kt: 8.0,
                toward_east_kt: -14.0,
            }),
        };
        let ranked = every
            .iter()
            .filter_map(|a| Some((rank(start, known, a)?, a)));
        let wanted = ranked.max_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let wanted = wanted.map(|(_, airport)| airport.point.ident.clone());
        let found = Glide::from(start, known).best;
        let ident = found.as_ref().map(|airport| airport.ident.clone());
        assert_eq!(ident, wanted, "{altitude_ft} ft at place {n}");
        if let Some(best) = found {
            let nm = |at: LatLon| at.distance_nm(start.at);
            let nearer = every
                .iter()
                .filter(|a| nm(a.point.at) < nm(best.at))
                .count();
            behind_many += u32::from(nearer > 12);
        }
        answers.push(ident);
    }
    assert!(behind_many >= 8, "{behind_many}: {answers:?}");
    assert!(answers.iter().any(Option::is_none), "{answers:?}");
}
