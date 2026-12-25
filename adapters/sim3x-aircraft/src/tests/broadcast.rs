//! What a forecaster, pilots and the notices tell of a stormy day.

use glam::DVec3;
use sim_atmosphere::{AtmosphereError, AtmosphereField, AtmosphereSample, IcingRegime};
use sim3x_avionics::navdata::{NavDb, NavPoint, PointKind};
use sim3x_avionics::sensed::{Advisory, AdvisoryKind, AirmetKind, Intensity, Reported, Weather};

use super::*;
use crate::data_link::DataLink;

/// Degrees east and north of the airport.
fn from_field(position: &Geodetic) -> [f64; 2] {
    [
        position.lon_rad.to_degrees() - FIELD.lon_deg,
        position.lat_rad.to_degrees() - FIELD.lat_deg,
    ]
}

/// West of the airport rough and icy air over low cloud, a line of storms to the north, a
/// single one to the south-east, a gale on the ground to the east and severe ice in one
/// spot of it.
pub(super) struct Storms;

const ROUGH_FT: [f64; 2] = [5_000.0, 13_000.0];
const ICE_FT: [f64; 2] = [7_000.0, 17_000.0];

impl AtmosphereField for Storms {
    fn sample(
        &self,
        position: &Geodetic,
        utc: UtcTime,
    ) -> Result<AtmosphereSample, AtmosphereError> {
        let mut sample = GeoidStandardAtmosphere::new().sample(position, utc)?;
        let [east, north] = from_field(position);
        let height_ft = position.height_m * FEET_PER_METRE;
        let between = |[low, high]: [f64; 2]| (low..high).contains(&height_ft);
        let weather = &mut sample.weather;
        if north > 1.2 || (east > 1.0 && north < -1.0 && east < 1.3 && north > -1.3) {
            weather.radar_reflectivity_dbz = 52.0;
            weather.lightning_flash_rate_per_min = 4.0;
            weather.liquid_water_content_kg_m3 = 1.0e-3;
            weather.turbulence_edr = 0.7;
        } else if east < -0.5 {
            weather.visibility_m = 1_600.0;
            if height_ft < 1_500.0 {
                weather.liquid_water_content_kg_m3 = 3.0e-4;
            }
            if between(ROUGH_FT) {
                weather.turbulence_edr = 0.2;
            }
            if between(ICE_FT) {
                weather.icing_severity = 0.5;
                weather.icing_regime = IcingRegime::SupercooledLargeDroplet;
            }
        } else if east > 0.5 {
            sample.wind_ned_m_s = DVec3::new(-20.0, 0.0, 0.0);
            if between(ICE_FT) && (0.8..1.2).contains(&east) && north.abs() < 0.2 {
                sample.weather.icing_severity = 0.9;
            }
        }
        Ok(sample)
    }
}

pub(super) fn heard(link: &mut DataLink, field: &dyn AtmosphereField, db: &dyn NavDb) -> Weather {
    (0..4_000).fold(Weather::default(), |_, step| {
        let utc_s = START_UNIX_S + f64::from(step) * STEP_S;
        link.listen(FIELD, utc_s, Some(field), db).unwrap()
    })
}

/// The advisories of a kind: how many, and the text and the outline of the first.
fn of_kind(weather: &Weather, kind: AdvisoryKind) -> Vec<&Advisory> {
    let all = weather.advisories.iter();
    all.filter(|advisory| advisory.kind == kind).collect()
}

/// Whether `at` is within `outline`, by the crossings of a line to the east.
fn within(outline: &[LatLon], at: LatLon) -> bool {
    let next = outline.iter().cycle().skip(1);
    let crossed = outline.iter().zip(next).filter(|(a, b)| {
        let part = (at.lat_deg - a.lat_deg) / (b.lat_deg - a.lat_deg);
        (a.lat_deg > at.lat_deg) != (b.lat_deg > at.lat_deg)
            && at.lon_deg < a.lon_deg + part * (b.lon_deg - a.lon_deg)
    });
    crossed.count() % 2 == 1
}

fn place(east: f64, north: f64) -> LatLon {
    LatLon::new(FIELD.lat_deg + north, FIELD.lon_deg + east)
}

#[test]
fn a_forecaster_draws_every_advisory_where_the_air_deserves_it() {
    let weather = heard(&mut DataLink::default(), &Storms, &World::default());
    let (west, east) = (place(-1.2, 0.0), place(1.2, 0.3));
    let rows = [
        (
            AirmetKind::LowVisibility,
            Some((west, "CIG BLW 010/VIS BLW 3SM")),
        ),
        (
            AirmetKind::Turbulence,
            Some((west, "MOD TURB BTN 060 AND 120")),
        ),
        (AirmetKind::Icing, Some((west, "MOD ICE BTN 080 AND 160"))),
        (
            AirmetKind::SurfaceWinds,
            Some((east, "SUSTAINED SFC WNDS GTR THAN 30KT")),
        ),
        // The wind is as strong at two thousand feet.
        (AirmetKind::WindShear, None),
        // There is no mountain.
        (AirmetKind::MountainObscuration, None),
    ];
    for (kind, expected) in rows {
        let drawn = of_kind(&weather, AdvisoryKind::Airmet(kind));
        let Some((at, what)) = expected else {
            assert_eq!(drawn, Vec::<&Advisory>::new(), "{kind:?}");
            continue;
        };
        let [advisory] = drawn[..] else {
            panic!("{kind:?}: {drawn:?}");
        };
        // From a quarter to two in the afternoon for six hours.
        let text = format!("G-AIRMET {}: {what}. VALID UNTIL 0219", kind.name());
        assert!(advisory.text.starts_with(&text), "{}", advisory.text);
        assert!(within(&advisory.outline, at), "{kind:?}");
        assert!(!within(&advisory.outline, FIELD), "{kind:?}");
    }
}

#[test]
fn a_line_of_storms_is_a_sigmet_and_a_single_one_the_centres() {
    let weather = heard(&mut DataLink::default(), &Storms, &World::default());
    let sigmets = of_kind(&weather, AdvisoryKind::Sigmet);
    let [line] = sigmets[..] else {
        panic!("{sigmets:?}");
    };
    assert!(within(&line.outline, place(0.0, 1.6)));
    assert!(
        line.text
            .starts_with("CONVECTIVE SIGMET 1 VALID UNTIL 02154")
            && line.text.contains("TOPS TO FL240"),
        "{}",
        line.text
    );
    let of_centre = of_kind(&weather, AdvisoryKind::CentreAdvisory);
    let [storm, ice] = of_centre[..] else {
        panic!("{of_centre:?}");
    };
    assert!(within(&storm.outline, place(1.15, -1.15)) && storm.text.contains("AREA TS"));
    assert!(within(&ice.outline, place(1.0, 0.0)));
    assert!(ice.text.contains("SEV ICE BTN 080 AND 160"), "{}", ice.text);
    for advisory in &weather.advisories {
        assert!((3..=40).contains(&advisory.outline.len()));
    }
}

#[test]
fn the_forecasts_of_turbulence_and_ice_have_every_altitude() {
    let weather = heard(&mut DataLink::default(), &Storms, &World::default());
    let altitudes = |of: &[sim3x_avionics::sensed::WeatherSlice]| {
        of.iter().map(|slice| slice.altitude_ft).collect::<Vec<_>>()
    };
    let every: Vec<f64> = (1..=12).map(|n| f64::from(n) * 2_000.0).collect();
    assert_eq!(altitudes(&weather.turbulence.of), every);
    assert_eq!(altitudes(&weather.icing.of), every);
    let west = place(-1.2, 0.0);
    let at = |of: &[sim3x_avionics::sensed::WeatherSlice], place| {
        of.iter()
            .map(|slice| slice.severity.at(place).unwrap())
            .collect::<Vec<_>>()
    };
    let moderate = Intensity::Moderate.level();
    let rough = every
        .iter()
        .map(|ft| u8::from((ROUGH_FT[0]..ROUGH_FT[1]).contains(ft)) * moderate);
    assert_eq!(at(&weather.turbulence.of, west), rough.collect::<Vec<_>>());
    let icy = every
        .iter()
        .map(|ft| u8::from((ICE_FT[0]..ICE_FT[1]).contains(ft)) * moderate);
    assert_eq!(at(&weather.icing.of, west), icy.collect::<Vec<_>>());
    let storm = at(&weather.turbulence.of, place(0.0, 1.6));
    assert!(
        storm
            .iter()
            .all(|level| *level == Intensity::Extreme.level())
    );
    for slice in &weather.icing.of {
        let icy = (ICE_FT[0]..ICE_FT[1]).contains(&slice.altitude_ft);
        assert_eq!(!slice.large_drops.is_empty(), icy, "{}", slice.altitude_ft);
    }
}

#[test]
fn lightning_strikes_where_it_storms_and_the_same_way_again() {
    let weather = heard(&mut DataLink::default(), &Storms, &World::default());
    let strikes = &weather.lightning.of;
    assert!(strikes.len() > 100, "{}", strikes.len());
    for strike in strikes {
        let stormy = strike.lat_deg > FIELD.lat_deg + 1.1 || strike.lon_deg > FIELD.lon_deg + 0.9;
        assert!(stormy, "{strike:?}");
    }
    let again = heard(&mut DataLink::default(), &Storms, &World::default());
    assert_eq!(again, weather);
}

/// Many airports, far more than the demonstration has.
pub(super) struct Airports(pub(super) World);

impl Airports {
    const COUNT: u32 = 90;

    fn points() -> impl Iterator<Item = NavPoint> {
        (0..Self::COUNT).map(|n| NavPoint {
            ident: format!("K{:02}X", n),
            elevation_ft: Some(100.0),
            longest_runway_ft: Some(if n % 3 == 0 { 2_800.0 } else { 6_000.0 }),
            towered: n % 5 == 1,
            at: place(f64::from(n % 10) * 0.3 - 1.5, f64::from(n / 10) * 0.3 - 1.2),
            ..World::default().nearest(PointKind::Airport, FIELD, 1)[0].clone()
        })
    }
}

/// The parts of a database that are the demonstration's.
macro_rules! as_in_the_demonstration {
    ($($name:ident($($arg:ident: $kind:ty),*) -> $gives:ty;)*) => {
        $(fn $name(&self, $($arg: $kind),*) -> $gives {
            self.0.$name($($arg),*)
        })*
    };
}

use sim3x_avionics::navdata::{
    Airport, AirportFrequency, Airspace, AirwayLeg, AirwayLevel, Edition, Obstacle, ProcedureHead,
    ProcedureLeg,
};

impl NavDb for Airports {
    fn airport(&self, ident: &str) -> Option<Airport> {
        let point = Self::points().find(|point| point.ident == ident)?;
        let airport = self.0.airport("KTST")?;
        Some(Airport { point, ..airport })
    }
    fn nearest(&self, _kind: PointKind, near: LatLon, limit: usize) -> Vec<NavPoint> {
        let mut points: Vec<_> = Self::points().collect();
        points.sort_by(|a, b| a.at.distance_nm(near).total_cmp(&b.at.distance_nm(near)));
        points.truncate(limit);
        points
    }
    as_in_the_demonstration! {
        editions() -> Vec<Edition>;
        named(ident: &str, near: LatLon) -> Vec<NavPoint>;
        starting_with(prefix: &str, near: LatLon, limit: usize) -> Vec<NavPoint>;
        searching(text: &str, city: bool, near: LatLon, limit: usize) -> Vec<NavPoint>;
        within(corners: [LatLon; 2], kinds: &[PointKind], limit: usize) -> Vec<NavPoint>;
        procedures(ident: &str) -> Vec<ProcedureHead>;
        procedure(ident: &str, key: &str, from: Option<&str>) -> Vec<ProcedureLeg>;
        airway_through(route: &str, through: &str) -> Vec<NavPoint>;
        airway_legs(near: LatLon, nm: f64, level: AirwayLevel, limit: usize) -> Vec<AirwayLeg>;
        airway(route: &str, from: &str, to: &str) -> Vec<NavPoint>;
        airspaces(near: LatLon, nm: f64) -> Vec<Airspace>;
        airspace_frequencies(space: &Airspace) -> Vec<AirportFrequency>;
        obstacles(near: LatLon, nm: f64) -> Vec<Obstacle>;
        terrain_ft(at: LatLon) -> Option<f64>;
        variation_deg(at: LatLon) -> f64;
    }
}

#[test]
fn pilots_report_the_air_they_met_within_the_hour() {
    let weather = heard(
        &mut DataLink::default(),
        &Storms,
        &Airports(World::default()),
    );
    let reports = &weather.pilot_reports;
    assert!((3..=20).contains(&reports.len()), "{}", reports.len());
    let mut kinds = [0; 3];
    for report in reports {
        assert!((0.0..=65.0).contains(&report.age_min), "{}", report.age_min);
        let [east, north] = [
            report.at.lon_deg - FIELD.lon_deg,
            report.at.lat_deg - FIELD.lat_deg,
        ];
        let in_a_storm = north > 1.2 || (east > 1.0 && north < -1.0 && east < 1.3 && north > -1.3);
        let (kind, truly) = match report.of {
            Reported::Turbulence(Intensity::Extreme) => (0, in_a_storm),
            Reported::Turbulence(Intensity::Moderate) => (0, !in_a_storm && east < -0.5),
            Reported::Icing(how) => (1, east < -0.5 || how == Intensity::Severe),
            Reported::Sky(_) => (2, !in_a_storm),
            Reported::Turbulence(_) => (0, false),
        };
        kinds[kind] += 1;
        assert!(truly, "{report:?}");
        assert_eq!(
            report.text.starts_with("UUA"),
            in_a_storm,
            "{}",
            report.text
        );
        for part in [
            " /OV K", "/TM ", "/FL0", "/TP C172", "/SK ", "/TA ", "/WV ", "/TB ", "/IC ",
        ] {
            assert!(report.text.contains(part), "{part} in {}", report.text);
        }
    }
    assert!(kinds[0] > 0 && kinds[2] > 0, "{kinds:?}");
}

/// What a receiver holds that listened for so many steps from `hour` on.
pub(super) fn heard_from(hour: u32, steps: u32) -> Weather {
    let db = Airports(World::default());
    let mut link = DataLink::default();
    let from_s = START_UNIX_S + f64::from(hour) * 3_600.0;
    (0..steps).fold(Weather::default(), |_, step| {
        let utc_s = from_s + f64::from(step) * STEP_S;
        link.listen(FIELD, utc_s, Some(&Storms), &db).unwrap()
    })
}

#[test]
fn some_airports_have_a_notice() {
    let mut every = 0;
    for hour in [0, 30, 60] {
        for notam in heard_from(hour, 700).notams {
            let begins = format!("!{} 0", &notam.ident[1..]);
            assert!(notam.text.starts_with(&begins), "{}", notam.text);
            assert!((0.0..=60.5).contains(&notam.age_min));
            every += 1;
        }
    }
    assert!(
        (9..=90).contains(&every),
        "{every} of {}",
        3 * Airports::COUNT
    );
}

#[test]
fn an_event_is_announced_a_day_before_and_closes_the_air_while_it_lasts() {
    let mut told: Vec<(String, Vec<bool>)> = Vec::new();
    for hour in (0..240).step_by(2) {
        for advisory in heard_from(hour, 60).advisories {
            let AdvisoryKind::FlightRestriction { active } = advisory.kind else {
                continue;
            };
            let effect = if active {
                "IN EFFECT UNTIL 2607"
            } else {
                "IN EFFECT 2607"
            };
            assert!(advisory.text.contains(effect), "{}", advisory.text);
            assert_eq!(advisory.outline.len(), 24);
            let (name, _) = advisory.text.split_once(':').unwrap();
            match told.iter_mut().find(|(known, _)| known == name) {
                Some((_, states)) => states.push(active),
                None => told.push((name.to_owned(), vec![active])),
            }
        }
    }
    assert!(!told.is_empty());
    // The first may have begun already, and the last not yet be over.
    let whole = told.iter().filter(|(_, states)| states.len() == 14);
    for (name, states) in whole.clone() {
        assert_eq!(states.iter().filter(|active| **active).count(), 2, "{name}");
        assert!(states.is_sorted(), "{name} opens again");
    }
    assert!(whole.count() > 0, "{told:?}");
}

#[test]
fn a_station_is_heard_until_the_horizon_hides_it() {
    use crate::data_link::Ground;
    let db = Airports(World::default());
    let mut ground = Ground::default();
    assert_eq!(
        ground.heard((FIELD, 3_000.0)),
        None,
        "nobody has looked yet"
    );
    ground.look(FIELD, START_UNIX_S, &db);
    let heard = |altitude_ft| ground.heard((FIELD, altitude_ft)).unwrap();
    let counts = [100.0, 1_000.0, 3_000.0, 10_000.0].map(|ft| heard(ft).len());
    assert!(counts.is_sorted() && counts[0] < counts[3], "{counts:?}");
    let high = heard(10_000.0);
    assert!(high.is_sorted_by(|one, other| one.signal >= other.signal));
    let towered: Vec<LatLon> = Airports::points()
        .filter(|p| p.towered)
        .map(|p| p.at)
        .collect();
    for (index, station) in high.iter().enumerate() {
        assert!(towered.contains(&station.at));
        assert!((0.0..=1.0).contains(&station.signal));
        let others = high.iter().skip(index + 1);
        assert!(
            others
                .into_iter()
                .all(|other| other.at.distance_nm(station.at) >= 40.0)
        );
    }
}
