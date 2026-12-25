mod many;

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use super::Merit;
use crate::demo::{FIELD, FIELD_FT, Flier, point};
use crate::earth::LatLon;
use crate::navdata::{NavDb, Obstacle, PointKind, RunwayLights, RunwaySurface, Usage};
use crate::sensed::Metar;

/// Long enough for the avionics to look around once more, seconds.
const LOOKS_S: f64 = 6.0;

/// An hour after noon at the airport, seconds since 1970.
const BY_DAY_S: f64 = 1_800_036_000.0;

/// An aircraft by day high over a place `nm` west of the airport, that flies toward `heading`.
fn high(nm: f64, above_ft: f64, heading: f64) -> Flier {
    let mut flier = Flier::at(270.0, nm, heading);
    flier.fault = |sensed| sensed.utc_s = Some(BY_DAY_S);
    flier.altitude_ft = FIELD_FT + above_ft;
    flier.wind = [0.0, 0.0];
    flier
}

fn best(flier: &Flier) -> Option<&str> {
    let best = flier.suite.glide.best.as_ref();
    best.map(|airport| airport.ident.as_str())
}

/// How far the ring lies from the aircraft in each direction.
fn reaches(flier: &Flier) -> Vec<f64> {
    let at = flier.suite.sensed.gps.unwrap().at;
    let ring = flier.suite.glide.ring.iter();
    ring.map(|place| place.distance_nm(at)).collect()
}

#[test]
fn an_obstacle_the_glide_does_not_clear_ends_it_there() {
    let mut flier = high(30.0, 6_000.0, 360.0);
    flier.fly(LOOKS_S);
    let open = reaches(&flier);
    let here = flier.suite.sensed.gps.unwrap().at;
    let tower = |course: f64, nm: f64, height_ft: f64| Obstacle {
        at: here.moved(course, nm),
        top_msl_ft: FIELD_FT + height_ft,
        height_ft,
        lighted: true,
    };
    // A tower in the way to the north, and one to the south that the glide passes over.
    flier.world.obstacles = vec![
        tower(0.0, open[0] - 1.0, 1_500.0),
        tower(180.0, open[18] / 2.0, 300.0),
    ];
    flier.fly(LOOKS_S);
    let now = reaches(&flier);
    let cut = |index: usize| open[index] - now[index];
    assert!((0.8..1.4).contains(&cut(0)), "{}", cut(0));
    for index in [2, 9, 18, 27, 34] {
        assert!(cut(index).abs() < 0.6, "{index}: {}", cut(index));
    }
}

#[test]
fn a_ridge_that_the_glide_does_not_clear_ends_it_there() {
    // A high ridge to the north, and one to the south that the glide passes over.
    fn relief(at: LatLon) -> f64 {
        let north_nm = (at.lat_deg - FIELD.lat_deg) * 60.0;
        FIELD_FT
            + match north_nm {
                nm if (4.0..5.0).contains(&nm) => 4_000.0,
                nm if (-5.0..-4.0).contains(&nm) => 2_000.0,
                _ => 0.0,
            }
    }
    let mut flier = high(30.0, 6_000.0, 360.0);
    flier.fly(LOOKS_S);
    let open = reaches(&flier);
    flier.world.relief = Some(relief);
    flier.fly(LOOKS_S);
    let now = reaches(&flier);
    assert!(open[0] > 7.0 && (3.0..4.1).contains(&now[0]), "{}", now[0]);
    for index in [9, 18, 27] {
        assert!((open[index] - now[index]).abs() < 0.6, "{index}");
    }
}

#[test]
fn the_ring_ends_where_the_ground_is_unknown() {
    let mut flier = high(30.0, 6_000.0, 360.0);
    flier.fly(LOOKS_S);
    let open = reaches(&flier);
    let here = flier.suite.sensed.gps.unwrap().at;
    // Four miles to the north nobody has measured the ground, two miles across.
    flier.world.uncharted = vec![(here.moved(0.0, 4.0), 1.0)];
    flier.fly(LOOKS_S);
    let now = reaches(&flier);
    assert!((2.0..3.2).contains(&now[0]), "{}", now[0]);
    for index in [9, 18, 27] {
        assert!((open[index] - now[index]).abs() < 0.6, "{index}");
    }
    // Where nothing at all is known of the ground there is no ring, and no airport to go to.
    let mut lost = high(3.0, 6_000.0, 90.0);
    lost.fly(LOOKS_S);
    assert_eq!(best(&lost), Some("KTST"));
    lost.world.uncharted = vec![(lost.at, 100.0)];
    lost.fly(LOOKS_S);
    assert_eq!((reaches(&lost).len(), best(&lost)), (0, None));
}

#[test]
fn turning_back_to_an_airport_costs_height() {
    let above_ft = 6.0 * 6_076.0 / Flier::touring().suite.aircraft.glide_ratio + 250.0;
    let mut ahead = high(6.0, above_ft, 90.0);
    ahead.fly(LOOKS_S);
    assert_eq!(best(&ahead), Some("KTST"));
    let mut behind = high(6.0, above_ft, 270.0);
    behind.fly(LOOKS_S);
    assert_eq!(best(&behind), None);
}

#[test]
fn a_longer_runway_is_better_and_height_for_a_circuit_counts_more() {
    let airports = |list: &[(&str, f64)]| {
        let mut flier = high(40.0, 5_000.0, 360.0);
        let here = flier.at;
        flier.world.more = list
            .iter()
            .map(|(ident, nm)| {
                let mut airport = point(ident, PointKind::Airport, 0.0, 0.0);
                airport.at = here.moved(0.0, *nm);
                airport
            })
            .collect();
        flier.fly(LOOKS_S);
        flier
    };
    let farthest = reaches(&airports(&[]))[0];
    let near = farthest * 0.4;
    // The longer of two paved runways, however long the shorter one is.
    let two = airports(&[("KABL", near), ("KCOL", near + 0.5)]);
    assert_eq!(best(&two), Some("KCOL"));
    // Grass with height for a circuit before pavement that is only just reached.
    let two = airports(&[("KDUN", near), ("KCOL", farthest - 0.5)]);
    assert_eq!(best(&two), Some("KDUN"));
}

#[test]
fn pavement_counts_before_length_and_length_before_the_wind() {
    let merit = |hard, length_ft, head_wind_kt| Merit {
        surveyed: true,
        seen: true,
        lit: true,
        public: true,
        long: true,
        calm: true,
        ample: true,
        hard,
        length_ft,
        head_wind_kt,
    };
    let better = |a: Merit, b: Merit| a.against(&b) == Ordering::Greater;
    assert!(better(
        merit(true, 2_500.0, 0.0),
        merit(false, 9_000.0, 20.0)
    ));
    assert!(better(
        merit(true, 6_000.0, 0.0),
        merit(true, 5_900.0, 20.0)
    ));
    assert!(better(merit(true, 6_000.0, 9.0), merit(true, 6_000.0, 3.0)));
}

#[test]
fn each_mark_against_an_airport_outweighs_all_that_come_after_it() {
    let good = Merit {
        surveyed: true,
        seen: true,
        lit: true,
        public: true,
        long: true,
        calm: true,
        ample: true,
        hard: true,
        length_ft: 1_000.0,
        head_wind_kt: 0.0,
    };
    let faults: [fn(&mut Merit); 8] = [
        |merit| merit.surveyed = false,
        |merit| merit.seen = false,
        |merit| merit.lit = false,
        |merit| merit.public = false,
        |merit| merit.long = false,
        |merit| merit.calm = false,
        |merit| merit.ample = false,
        |merit| merit.hard = false,
    ];
    for (n, fault) in faults.iter().enumerate() {
        // An airport with one fault against one with every lesser one.
        let (mut one, mut lesser) = (good, good);
        fault(&mut one);
        one.length_ft = 9_000.0;
        for fault in &faults[n + 1..] {
            fault(&mut lesser);
        }
        assert_eq!(one.against(&lesser), Ordering::Less, "{n}");
        assert_eq!(lesser.against(&one), Ordering::Greater, "{n}");
    }
}

/// The runways of the airport `ident` have these lights.
fn light(flier: &mut Flier, ident: &str, lights: RunwayLights) {
    let mut lit = flier.world.airport(ident).unwrap();
    for runway in &mut lit.runways {
        runway.lights = lights;
    }
    flier.world.fields = vec![lit];
    flier.world.more.retain(|airport| airport.ident != ident);
}

#[test]
fn a_runway_without_lights_counts_little_at_night_and_in_bad_weather() {
    use RunwayLights::{FullTime, None as Dark, PartTime, Piloted, Unknown};
    let night = |flier: &mut Flier| flier.fault = |_| {};
    let choice = |lights, dark: bool, reports: &[_]| {
        let mut flier = reported(reports);
        light(&mut flier, "KCOL", lights);
        if dark {
            night(&mut flier);
        }
        flier.fly(LOOKS_S);
        best(&flier).map(alloc::string::ToString::to_string)
    };
    // The longer runway, as long as it can be seen.
    assert_eq!(choice(Dark, false, &[]).as_deref(), Some("KCOL"));
    assert_eq!(choice(Dark, true, &[]).as_deref(), Some("KABL"));
    for lights in [FullTime, PartTime, Piloted(122_800), Unknown] {
        let chosen = choice(lights, true, &[]);
        assert_eq!(chosen.as_deref(), Some("KCOL"), "{lights:?}");
    }
    let fog = [("KCOL", None, Some(0.5)), ("KABL", None, Some(0.5))];
    assert_eq!(choice(Dark, false, &fog).as_deref(), Some("KABL"));
    assert_eq!(choice(FullTime, false, &fog).as_deref(), Some("KCOL"));
}

#[test]
fn the_display_points_at_the_longest_runway_whatever_else_speaks_against_it() {
    let mut flier = reported(&[("KCOL", Some(200.0), Some(0.5))]);
    make_private(&mut flier, "KCOL");
    flier.fault = |_| {};
    flier.fly(LOOKS_S);
    let pointed = |flier: &Flier| flier.suite.glide.pointed.clone().map(|point| point.ident);
    assert_eq!(best(&flier), Some("KABL"));
    assert_eq!(pointed(&flier).as_deref(), Some("KCOL"));
    // Pavement, and before it height for a circuit, count for the display too.
    let mut grass = flier.world.airport("KCOL").unwrap();
    for runway in &mut grass.runways {
        runway.surface = RunwaySurface::Turf;
    }
    flier.world.fields = vec![grass];
    flier.fly(LOOKS_S);
    assert_eq!(pointed(&flier).as_deref(), Some("KABL"));
}

#[test]
fn an_installation_may_demand_a_paved_runway() {
    let mut flier = high(40.0, 5_000.0, 360.0);
    let mut grass = point("KDUN", PointKind::Airport, 0.0, 0.0);
    grass.at = flier.at.moved(0.0, 3.0);
    flier.world.more = vec![grass];
    flier.fly(LOOKS_S);
    assert_eq!(best(&flier), Some("KDUN"));
    flier.suite.aircraft.glide_limits.paved_only = true;
    flier.fly(LOOKS_S);
    assert_eq!(best(&flier), None);
}

/// Only the owner of the airport `ident` may use it.
fn make_private(flier: &mut Flier, ident: &str) {
    let mut owned = flier.world.airport(ident).unwrap();
    owned.usage = Usage::Private;
    flier.world.fields = vec![owned];
    flier.world.more.retain(|airport| airport.ident != ident);
}

#[test]
fn a_private_strip_in_clear_weather_beats_a_public_field_under_low_cloud() {
    let choice = |reports: &[_]| {
        let mut flier = reported(reports);
        make_private(&mut flier, "KABL");
        flier.fly(LOOKS_S);
        best(&flier).map(alloc::string::ToString::to_string)
    };
    let clear = ("KABL", None, Some(10.0));
    let low = ("KCOL", Some(500.0), Some(10.0));
    assert_eq!(choice(&[low, clear]).as_deref(), Some("KABL"));
    assert_eq!(choice(&[low]).as_deref(), Some("KABL"));
    assert_eq!(choice(&[]).as_deref(), Some("KCOL"));
}

#[test]
fn private_airports_short_runways_and_gusts_put_an_airport_behind() {
    type Change = fn(&mut Flier);
    let private: Change = |flier| make_private(flier, "KCOL");
    let gusty: Change = |flier| {
        for report in &mut flier.weather.as_mut().unwrap().metars {
            report.gust_kt = Some(30.0);
        }
    };
    let steady: Change = |flier| flier.suite.aircraft.glide_limits.greatest_gust_kt = Some(29.0);
    let choice = |changes: &[Change]| {
        let mut flier = reported(&[("KCOL", None, None)]);
        for change in changes {
            change(&mut flier);
        }
        flier.fly(LOOKS_S);
        best(&flier).map(alloc::string::ToString::to_string)
    };
    // The longer runway, unless something speaks against its airport.
    assert_eq!(choice(&[]).as_deref(), Some("KCOL"));
    assert_eq!(choice(&[private]).as_deref(), Some("KABL"));
    // Gusts count only for an aircraft whose installation has a limit for them.
    assert_eq!(choice(&[gusty]).as_deref(), Some("KCOL"));
    assert_eq!(choice(&[steady]).as_deref(), Some("KCOL"));
    assert_eq!(choice(&[gusty, steady]).as_deref(), Some("KABL"));
}

#[test]
fn a_runway_shorter_than_the_least_counts_after_height_for_a_circuit_only_without_a_limit() {
    // Height for a circuit over the short runway, and hardly any over the long one.
    let with = |least_runway_ft: Option<f64>| {
        let mut flier = high(40.0, 5_000.0, 360.0);
        flier.suite.aircraft.glide_limits.least_runway_ft = least_runway_ft;
        flier.fly(LOOKS_S);
        let far = reaches(&flier)[0];
        let field = |ident: &str, nm| {
            let mut airport = point(ident, PointKind::Airport, 0.0, 0.0);
            airport.at = flier.at.moved(0.0, nm);
            airport
        };
        flier.world.more = vec![field("KABL", far * 0.3), field("KCOL", far - 0.6)];
        flier.fly(LOOKS_S);
        let lengths = ["KABL", "KCOL"].map(|ident| {
            let airport = flier.world.airport(ident).unwrap();
            airport.runways[0].length_ft
        });
        (
            best(&flier).map(alloc::string::ToString::to_string),
            lengths,
        )
    };
    let (free, [short, long]) = with(None);
    assert!(short < long);
    assert_eq!(free.as_deref(), Some("KABL"));
    assert_eq!(with(Some(short)).0.as_deref(), Some("KABL"));
    assert_eq!(with(Some(short + 1.0)).0.as_deref(), Some("KCOL"));
}

#[test]
fn an_airport_behind_what_the_glide_does_not_clear_is_out_of_reach() {
    let mut flier = high(6.0, 6_000.0, 90.0);
    flier.fly(LOOKS_S);
    assert_eq!(best(&flier), Some("KTST"));
    flier.world.obstacles = vec![Obstacle {
        at: FIELD.moved(270.0, 2.0),
        top_msl_ft: 9_000.0,
        height_ft: 8_950.0,
        lighted: true,
    }];
    flier.fly(LOOKS_S);
    assert_eq!(best(&flier), None);
}

/// Two paved airports ahead within reach, the longer runway at `KCOL`, with these reports.
fn reported(reports: &[(&str, Option<f64>, Option<f64>)]) -> Flier {
    let mut flier = high(40.0, 5_000.0, 360.0);
    let here = flier.at;
    let near = |(ident, nm): (&str, f64)| {
        let mut airport = point(ident, PointKind::Airport, 0.0, 0.0);
        airport.at = here.moved(0.0, nm);
        airport
    };
    flier.world.more = [("KABL", 3.0), ("KCOL", 3.5)].map(near).to_vec();
    let mut weather = Flier::touring().weather.unwrap();
    let any = weather.metars[0].clone();
    let metars = reports
        .iter()
        .map(|(ident, ceiling_ft, visibility_sm)| Metar {
            ident: (*ident).into(),
            ceiling_ft: *ceiling_ft,
            visibility_sm: *visibility_sm,
            ..any.clone()
        });
    weather.metars = metars.collect();
    flier.weather = Some(weather);
    flier.fly(LOOKS_S);
    flier
}

#[test]
fn an_airport_below_marginal_visual_weather_comes_last() {
    let best_with = |reports: &[_]| {
        let flier = reported(reports);
        best(&flier).map(alloc::string::ToString::to_string)
    };
    for (reports, wanted) in [
        (vec![], "KCOL"),
        (vec![("KCOL", Some(1_000.0), Some(3.0))], "KCOL"),
        (vec![("KCOL", Some(900.0), Some(10.0))], "KABL"),
        (vec![("KCOL", None, Some(2.5))], "KABL"),
        // As bad at both, so the runway counts again.
        (
            vec![("KCOL", None, Some(2.0)), ("KABL", Some(400.0), None)],
            "KCOL",
        ),
    ] {
        assert_eq!(best_with(&reports).as_deref(), Some(wanted), "{reports:?}");
    }
}

#[test]
fn the_runway_to_land_on_lies_into_the_wind() {
    let mut flier = high(6.0, 6_000.0, 90.0);
    let mut landing = |wind: [f64; 2]| {
        flier.wind = wind;
        flier.fly(60.0);
        let airport = flier.world.airport("KTST").unwrap();
        let runway = flier.suite.glide.runway.clone().unwrap();
        let ident = runway.ident.unwrap();
        let mut ends = airport.runways.iter().flat_map(|runway| &runway.ends);
        let course = ends.find(|end| end.ident == ident).unwrap();
        assert!(runway.length_ft > 2_000.0 && runway.width_ft.unwrap() > 20.0);
        assert_eq!(runway.hard, Some(true));
        (ident, course.course_deg.to_radians())
    };
    // The runway lies east and west, and the wind blows toward one or the other.
    for toward_east in [20.0, -20.0] {
        let (ident, course) = landing([0.0, toward_east]);
        assert!(libm::sin(course) * toward_east < 0.0, "{ident}");
    }
}

#[test]
fn the_wind_that_is_reported_on_the_ground_chooses_the_runway() {
    let mut flier = high(6.0, 6_000.0, 90.0);
    // Aloft it blows from the west, on the ground from the east.
    flier.wind = [0.0, 20.0];
    flier.fly(LOOKS_S);
    let landing = |flier: &Flier| flier.suite.glide.runway.clone().unwrap().ident.unwrap();
    assert_eq!(landing(&flier), "27");
    let mut weather = Flier::touring().weather.unwrap();
    let report = weather.metars.iter_mut().find(|m| m.ident == "KTST");
    let report = report.unwrap();
    (report.wind_deg, report.wind_kt) = (Some(80.0), 12.0);
    flier.weather = Some(weather);
    flier.fly(LOOKS_S);
    assert_eq!(landing(&flier), "09");
}

#[test]
fn a_field_that_reports_no_weather_has_the_wind_of_the_next_report() {
    let mut flier = high(6.0, 6_000.0, 90.0);
    flier.wind = [0.0, 20.0];
    let any = Flier::touring().weather.unwrap().metars[0].clone();
    let mut landing = |reports: &[(f64, Option<f64>)]| {
        let mut weather = Flier::touring().weather.unwrap();
        let report = |&(nm, wind_deg): &(f64, _)| Metar {
            ident: "KNXT".into(),
            at: FIELD.moved(200.0, nm),
            wind_deg,
            wind_kt: 12.0,
            ceiling_ft: Some(100.0),
            ..any.clone()
        };
        weather.metars = reports.iter().map(report).collect();
        flier.weather = Some(weather);
        flier.fly(LOOKS_S);
        flier.suite.glide.runway.clone().unwrap().ident.unwrap()
    };
    // Aloft it blows from the west.
    assert_eq!(landing(&[]), "27");
    assert_eq!(landing(&[(4.9, Some(80.0))]), "09");
    assert_eq!(landing(&[(5.1, Some(80.0))]), "27");
    // The nearer report counts, but not one that names no direction.
    assert_eq!(landing(&[(4.0, Some(80.0)), (2.0, Some(280.0))]), "27");
    assert_eq!(landing(&[(4.0, Some(80.0)), (2.0, None)]), "09");
}
