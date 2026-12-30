//! Radials flown to a station and past it, in wind.

use sim_geo::{LocalFrame, geodetic_to_ecef};
use sim3x_avionics::command::{NavCommand, RadioCommand, TunerId};
use sim3x_avionics::earth::METRES_PER_NM;
use sim3x_avionics::suite::afcs::Lateral;
use sim3x_avionics::suite::nav::NavSource;

use super::localizers::{Crosswind, WINDS};
use super::*;

/// The range at Dupont.
pub(super) const DUPONT: LatLon = LatLon::new(39.678_14, -75.607_09);
pub(super) const DUPONT_KHZ: u32 = 114_000;
/// Today's variation there.
const VARIATION_DEG: f64 = -11.6;
/// Half a dot of the two on each side of the needle, as a fraction of full scale.
const HALF_A_DOT: f64 = 0.25;
/// Nearer to the station than this a radial is so narrow that any distance beside it is much.
const NARROW_NM: f64 = 1.5;

/// An aircraft `out_nm` before the station on the radial that was centred there, with VOR
/// flown and settled, in a wind across.
fn inbound(out_nm: f64, [steady_m_s, swell_m_s]: [f64; 2]) -> Flown {
    let start = DUPONT.moved(200.0, out_nm);
    let course_deg = start.course_deg(DUPONT);
    let air = Crosswind {
        toward_rad: (course_deg + 90.0).to_radians(),
        steady_m_s,
        swell_m_s,
    };
    let mut flown = Flown::in_air(start, course_deg, 5_000.0, SharedAir::new(air));
    flown.world.variation_deg = VARIATION_DEG;
    let station = RadioCommand::Active(TunerId::Nav(0), DUPONT_KHZ);
    flown.send(Command::Radio(station));
    flown.fly(1.0);
    flown.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    flown.fly(0.1);
    flown.send(Command::Select(Select::CentreCourse));
    flown.engage_level();
    flown.press(AfcsKey::Navigation);
    flown.fly(90.0);
    assert_eq!(flown.deck.suite.afcs.lateral(), Some(Lateral::Vor));
    flown
}

/// How far the aircraft is from the station over the ground, nautical miles, negative once it
/// has passed it.
fn to_go_nm(flown: &Flown) -> f64 {
    let site = Geodetic::from_degrees(DUPONT.lat_deg, DUPONT.lon_deg, 0.0);
    let there = geodetic_to_ecef(&flown.position()) - geodetic_to_ecef(&site);
    let ned = LocalFrame::at(&site).ecef_to_ned_vector(there);
    let (sin, cos) = DUPONT
        .moved(200.0, 10.0)
        .course_deg(DUPONT)
        .to_radians()
        .sin_cos();
    let before = -(ned.x * cos + ned.y * sin);
    ned.x.hypot(ned.y).copysign(before) / METRES_PER_NM
}

/// Flies on until the station is `until_nm` ahead, and looks at the avionics every second.
fn fly_until(flown: &mut Flown, until_nm: f64, mut each: impl FnMut(&Suite)) {
    let seconds = 2.0 * (to_go_nm(flown) - until_nm) * METRES_PER_NM / CRUISE_M_S;
    for _ in 0..seconds as usize {
        if to_go_nm(flown) <= until_nm {
            return;
        }
        flown.fly(1.0);
        each(&flown.deck.suite);
    }
    panic!("still {} NM to go", to_go_nm(flown));
}

fn needle(suite: &Suite) -> f64 {
    suite.nav.cdi.right.expect("a needle").abs()
}

#[test]
fn a_radial_is_followed_within_half_a_dot_in_every_wind() {
    for wind in WINDS {
        for [out_nm, until_nm] in [[44.0, 34.0], [14.0, NARROW_NM]] {
            let mut flown = inbound(out_nm, wind);
            let mut off = 0.0_f64;
            fly_until(&mut flown, until_nm, |suite| {
                assert_eq!(suite.afcs.lateral(), Some(Lateral::Vor), "{wind:?}");
                off = off.max(needle(suite));
            });
            assert!(off < HALF_A_DOT, "{off} of full scale in {wind:?}");
        }
    }
}

/// Over the station there is no signal: the wings are level until the radial is there again.
#[test]
fn behind_the_station_the_radial_is_met_again() {
    for wind in WINDS.into_iter().filter(|[_, swell_m_s]| *swell_m_s == 0.0) {
        let mut flown = inbound(5.0, wind);
        let mut modes = Vec::new();
        fly_until(&mut flown, -4.0, |suite| modes.push(suite.afcs.lateral()));
        modes.dedup();
        let passed = [Lateral::Vor, Lateral::Roll, Lateral::Vor].map(Some);
        assert_eq!(modes, passed, "{wind:?}");
        let off = needle(&flown.deck.suite);
        assert!(off < HALF_A_DOT, "{off} of full scale in {wind:?}");
    }
}
