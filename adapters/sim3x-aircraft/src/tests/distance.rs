//! Distance measuring in flight, read from the stations the receivers hear.

use sim_geo::geodetic_to_ecef;
use sim3x_avionics::command::{NavCommand, RadioCommand, TunerId};
use sim3x_avionics::earth::METRES_PER_NM;
use sim3x_avionics::sensed::{NavGuidance, NavSignal};
use sim3x_avionics::suite::afcs::Lateral;
use sim3x_avionics::suite::nav::NavSource;

use super::*;

/// The range at Dupont, 114.0 MHz, and its height above the sea in feet.
const DUPONT: (LatLon, f64) = (LatLon::new(39.678_14, -75.607_09), 70.0);
/// The range at Hagerstown, 109.8 MHz, which stands alone.
const HAGERSTOWN: LatLon = LatLon::new(39.697_73, -77.855_71);
/// The distance station of the localizer of Philadelphia's runway 9R, 109.3 MHz.
const PHILADELPHIA: (LatLon, f64) = (LatLon::new(39.868_69, -75.229_73), 24.0);

/// An aeroplane on the way to that runway, on which the tower lands its traffic. The
/// localizer of the other end has the same frequency and is off meanwhile.
fn to_philadelphia(at: LatLon, heading_deg: f64) -> Flown {
    let mut flown = Flown::at(at, heading_deg);
    flown.runway = Some(RunwayInUse {
        threshold: Geodetic::from_degrees(39.8606, -75.2757, 0.0),
        true_course_rad: 75.4_f64.to_radians(),
    });
    flown
}

fn tune(flown: &mut Flown, khz: u32) {
    let first = TunerId::Nav(0);
    flown.send(Command::Radio(RadioCommand::Active(first, khz)));
    flown.fly(1.0);
}

fn signal(flown: &Flown) -> Option<&NavSignal> {
    flown.deck.suite.sensed.nav[0].as_ref()
}

fn dme_nm(flown: &Flown) -> f64 {
    signal(flown).unwrap().dme_nm.unwrap()
}

/// The straight line from the aeroplane to a station, nautical miles.
fn true_nm(flown: &Flown, (at, elevation_ft): (LatLon, f64)) -> f64 {
    let geoid_m = egm96_undulation_m(at.lat_deg.to_radians(), at.lon_deg.to_radians());
    let height_m = elevation_ft / FEET_PER_METRE + geoid_m;
    let station = Geodetic::from_degrees(at.lat_deg, at.lon_deg, height_m);
    let station = geodetic_to_ecef(&station);
    station.distance(geodetic_to_ecef(&flown.position())) / METRES_PER_NM
}

#[test]
fn a_radial_is_flown_in_with_the_distance_counting_down() {
    let start = DUPONT.0.moved(200.0, 12.0);
    let mut flown = Flown::at(start, start.course_deg(DUPONT.0));
    // The set comes up on Wilmington's localizer, which measures no distance.
    let first = signal(&flown).unwrap();
    assert_eq!((first.ident.as_str(), first.dme_nm), ("IILG", None));
    tune(&mut flown, 114_000);
    assert_eq!(signal(&flown).unwrap().ident, "DQO");
    let before = dme_nm(&flown);
    assert!((before - true_nm(&flown, DUPONT)).abs() < 0.02, "{before}");
    flown.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    flown.fly(0.1);
    flown.send(Command::Select(Select::CentreCourse));
    flown.engage_level();
    flown.press(AfcsKey::Navigation);
    let (mut last, mut worst, mut off) = (before, 0.0_f64, 0.0_f64);
    flown.watch(240.0, |flown| {
        let read = dme_nm(flown);
        assert!(read < last + 0.001, "{read} after {last}");
        last = read;
        worst = worst.max((read - true_nm(flown, DUPONT)).abs());
        off = off.max(flown.deck.suite.nav.cdi.right.unwrap().abs());
    });
    assert_eq!(flown.deck.suite.afcs.lateral(), Some(Lateral::Vor));
    assert!(worst < 0.02, "wrong by {worst} NM");
    assert!((3.0..6.0).contains(&last), "{last} NM left of {before}");
    assert!(off < 0.3, "{off} of full scale off the radial");
}

#[test]
fn a_localizer_is_followed_in_as_its_station_comes_nearer() {
    // Eleven miles out and half a mile beside the final course, which leads east-northeast.
    let start = PHILADELPHIA.0.moved(255.4, 11.0).moved(165.4, 0.5);
    let mut flown = to_philadelphia(start, 50.0);
    tune(&mut flown, 109_300);
    flown.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    flown.engage_level();
    flown.press(AfcsKey::Navigation);
    flown.fly(60.0);
    assert_eq!(flown.deck.suite.afcs.lateral(), Some(Lateral::Localizer));
    let (mut off, mut bank) = (0.0_f64, 0.0_f64);
    flown.watch(230.0, |flown| {
        off = off.max(flown.deck.suite.nav.cdi.right.unwrap().abs());
        bank = bank.max(flown.bank_pitch()[0].abs());
    });
    assert!(dme_nm(&flown) < 2.5, "{} NM", dme_nm(&flown));
    assert!(off < 0.15, "{off} of full scale off the course");
    assert!(bank < 5.0, "banked {bank} degrees on the course");
}

#[test]
fn a_range_that_stands_alone_gives_its_radial_and_no_distance() {
    let mut flown = Flown::at(HAGERSTOWN.moved(90.0, 10.0), 270.0);
    tune(&mut flown, 109_800);
    let heard = signal(&flown).unwrap();
    assert!(matches!(heard.guidance, NavGuidance::Vor { .. }));
    assert_eq!((heard.ident.as_str(), heard.dme_nm), ("HGR", None));
}

#[test]
fn the_distance_on_an_approach_is_that_of_its_localizer() {
    let start = PHILADELPHIA.0.moved(255.0, 10.0);
    let mut flown = to_philadelphia(start, 75.0);
    tune(&mut flown, 109_300);
    let heard = signal(&flown).unwrap();
    assert!(matches!(heard.guidance, NavGuidance::Localizer { .. }));
    assert_eq!(heard.ident, "IPHL");
    let wrong = dme_nm(&flown) - true_nm(&flown, PHILADELPHIA);
    assert!(wrong.abs() < 0.02, "wrong by {wrong} NM");
    // Another frequency is another station.
    tune(&mut flown, 114_000);
    let wrong = dme_nm(&flown) - true_nm(&flown, DUPONT);
    assert!(wrong.abs() < 0.02, "wrong by {wrong} NM");
}
