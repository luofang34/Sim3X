//! Low passes down real localizers and on past their antennas, in wind.

use glam::DVec3;
use sim_atmosphere::{AtmosphereError, AtmosphereField, AtmosphereSample};
use sim_geo::{LocalFrame, geodetic_to_ecef};
use sim3x_avionics::command::{NavCommand, RadioCommand, TunerId};
use sim3x_avionics::suite::afcs::Lateral;
use sim3x_avionics::suite::nav::NavSource;

use super::*;

/// Seconds in which a wind swells and abates.
const SWELL_S: f64 = 20.0;
/// Winds across the course, from the left when positive, and how much they swell, metres per
/// second.
pub(super) const WINDS: [[f64; 2]; 5] =
    [[0.0, 0.0], [8.0, 0.0], [-8.0, 0.0], [8.0, 4.0], [-8.0, 4.0]];

/// A wind across a course that leads to `toward_rad` on its right.
pub(super) struct Crosswind {
    pub(super) toward_rad: f64,
    pub(super) steady_m_s: f64,
    pub(super) swell_m_s: f64,
}

impl AtmosphereField for Crosswind {
    fn sample(&self, at: &Geodetic, utc: UtcTime) -> Result<AtmosphereSample, AtmosphereError> {
        let mut air = GeoidStandardAtmosphere::new().sample(at, utc)?;
        let phase = (utc.unix_seconds() - START_UNIX_S) / SWELL_S * core::f64::consts::TAU;
        let across = self.steady_m_s + self.swell_m_s * phase.sin();
        let (sin, cos) = self.toward_rad.sin_cos();
        air.wind_ned_m_s = DVec3::new(across * cos, across * sin, 0.0);
        Ok(air)
    }
}

/// A localizer as it is published.
struct Localizer {
    ident: &'static str,
    khz: u32,
    antenna: LatLon,
    elevation_ft: f64,
    /// True, degrees.
    course_deg: f64,
    /// Today's variation there. The one its magnetic course is published with is older.
    variation_deg: f64,
}

/// Neither a back course nor a distance measured at it: the signal ends at the antenna.
const WILMINGTON: Localizer = Localizer {
    ident: "IILG",
    khz: 110_300,
    antenna: LatLon::new(39.691_24, -75.601_3),
    elevation_ft: 46.0,
    course_deg: 5.07,
    variation_deg: -11.6,
};
/// A distance, and no back course.
const PHILADELPHIA: Localizer = Localizer {
    ident: "IPHL",
    khz: 109_300,
    antenna: LatLon::new(39.869_77, -75.230_32),
    elevation_ft: 9.0,
    course_deg: 75.47,
    variation_deg: -11.8,
};
/// A back course, and no distance.
const HOUMA: Localizer = Localizer {
    ident: "IHUM",
    khz: 108_500,
    antenna: LatLon::new(29.555_15, -90.660_38),
    elevation_ft: 2.0,
    course_deg: 180.33,
    variation_deg: -1.2,
};
/// Both.
const BROWNSVILLE: Localizer = Localizer {
    ident: "IBRO",
    khz: 110_300,
    antenna: LatLon::new(25.896_31, -97.413_3),
    elevation_ft: 24.0,
    course_deg: 135.4,
    variation_deg: 2.9,
};

/// The bank that the attitude reference gives at its steepest, degrees, and the farthest off
/// the line, metres.
#[derive(Debug, Clone, Copy, Default)]
struct Worst {
    bank_deg: f64,
    off_m: f64,
}

/// What a pass was like on the approach, and from 500 m before the antenna to 3 km behind it.
#[derive(Debug, Default)]
struct Pass {
    approach: Worst,
    antenna: Worst,
}

impl Localizer {
    /// An aircraft low on the way to the antenna on the true course `inbound_deg`, `aside_nm`
    /// to the right of the line and heading `onto_deg` to the left of it, with the receiver
    /// on this station and NAV pressed.
    fn on_the_way(
        &self,
        inbound_deg: f64,
        [aside_nm, onto_deg]: [f64; 2],
        [steady_m_s, swell_m_s]: [f64; 2],
    ) -> Flown {
        let air = Crosswind {
            toward_rad: (inbound_deg + 90.0).to_radians(),
            steady_m_s,
            swell_m_s,
        };
        let on_line = self.antenna.moved(inbound_deg + 180.0, 7.5);
        let start = on_line.moved(inbound_deg + 90.0, aside_nm);
        let heading_deg = (inbound_deg - onto_deg).rem_euclid(360.0);
        let height_ft = self.elevation_ft + 300.0;
        let mut flown = Flown::in_air(start, heading_deg, height_ft, SharedAir::new(air));
        flown.world.variation_deg = self.variation_deg;
        flown.world.localizers = vec![(self.ident.to_owned(), self.antenna)];
        let threshold = self.antenna.moved(self.course_deg + 180.0, 1.6);
        flown.runway = Some(RunwayInUse {
            threshold: Geodetic::from_degrees(threshold.lat_deg, threshold.lon_deg, 0.0),
            true_course_rad: self.course_deg.to_radians(),
        });
        let station = RadioCommand::Active(TunerId::Nav(0), self.khz);
        flown.send(Command::Radio(station));
        flown.fly(1.0);
        flown.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
        flown.engage_level();
        flown.press(AfcsKey::Navigation);
        flown
    }

    /// Flies over the antenna and on. The approach counts from `from_m` before it.
    fn passed(&self, mut flown: Flown, inbound_deg: f64, from_m: f64) -> Pass {
        let site = Geodetic::from_degrees(self.antenna.lat_deg, self.antenna.lon_deg, 0.0);
        let (frame, origin) = (LocalFrame::at(&site), geodetic_to_ecef(&site));
        let (sin, cos) = inbound_deg.to_radians().sin_cos();
        let mut pass = Pass::default();
        flown.watch(330.0, |flown| {
            let ned = frame.ecef_to_ned_vector(geodetic_to_ecef(&flown.position()) - origin);
            let (along_m, across_m) = (ned.x * cos + ned.y * sin, ned.y * cos - ned.x * sin);
            let worst = if (-from_m..-500.0).contains(&along_m) {
                &mut pass.approach
            } else if (-500.0..3_000.0).contains(&along_m) {
                &mut pass.antenna
            } else {
                return;
            };
            worst.bank_deg = worst.bank_deg.max(flown.bank_pitch()[0].abs());
            worst.off_m = worst.off_m.max(across_m.abs());
        });
        pass
    }

    /// Down the front course in all the winds. The line goes on behind the antenna where the
    /// signal does.
    fn is_followed(&self, has_back_course: bool) {
        for wind in WINDS {
            let flown = self.on_the_way(self.course_deg, [0.02, 0.0], wind);
            let pass = self.passed(flown, self.course_deg, 7_000.0);
            let told = format!("{} in {wind:?}: {pass:?}", self.ident);
            assert!(pass.approach.off_m < 25.0, "{told}");
            let (most_deg, there) = (pass.approach.bank_deg + 1.0, pass.antenna);
            assert!(
                (0.0..most_deg).contains(&there.bank_deg) && there.off_m > 0.0,
                "{told}"
            );
            assert!(!has_back_course || there.off_m < 25.0, "{told}");
        }
    }
}

#[test]
fn a_localizer_is_followed_until_its_signal_ends() {
    WILMINGTON.is_followed(false);
}

#[test]
fn a_localizer_with_a_distance_is_followed_until_its_signal_ends() {
    PHILADELPHIA.is_followed(false);
}

#[test]
fn a_localizer_is_followed_out_on_its_back_course() {
    HOUMA.is_followed(true);
}

#[test]
fn a_localizer_with_a_distance_is_followed_out_on_its_back_course() {
    BROWNSVILLE.is_followed(true);
}

#[test]
fn a_back_course_is_met_and_followed_in_over_the_antenna() {
    let inbound_deg = BROWNSVILLE.course_deg + 180.0;
    for wind in WINDS {
        let mut flown = BROWNSVILLE.on_the_way(inbound_deg, [0.8, 30.0], wind);
        let armed = flown.deck.suite.afcs.lateral_armed();
        assert_eq!(armed, Some(Lateral::BackCourse), "{wind:?}");
        flown.fly(75.0);
        assert_eq!(flown.deck.suite.afcs.lateral(), Some(Lateral::BackCourse));
        let pass = BROWNSVILLE.passed(flown, inbound_deg, 5_000.0);
        let told = format!("in {wind:?}: {pass:?}");
        let off_m = pass.approach.off_m.max(pass.antenna.off_m);
        assert!(off_m < 15.0, "{told}");
        assert!(
            pass.antenna.bank_deg < pass.approach.bank_deg + 1.0,
            "{told}"
        );
    }
}
