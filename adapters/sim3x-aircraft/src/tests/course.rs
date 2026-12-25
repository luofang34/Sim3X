//! The needle of a localizer against the width its course is listed with.

use sim_geo::{LocalFrame, geodetic_to_ecef};
use sim3x_avionics::command::{NavCommand, RadioCommand, TunerId};
use sim3x_avionics::suite::nav::NavSource;

use super::*;

/// A localizer as the FAA lists it.
pub(super) struct Listed {
    khz: u32,
    ident: &'static str,
    antenna: LatLon,
    course_true_deg: f64,
    /// From full scale on one side to full scale on the other, degrees.
    pub(super) width_deg: f64,
}

/// Newark 22L. Its threshold is displaced, so the course is wider than the length of the
/// runway tells.
pub(super) const NEWARK: Listed = Listed {
    khz: 108_700,
    ident: "ILSQ",
    antenna: LatLon::new(40.674_713_7, -74.176_070_4),
    course_true_deg: 205.83,
    width_deg: 4.27,
};

/// Washington National 19, which comes in along the river and not in line with the runway.
const WASHINGTON: Listed = Listed {
    khz: 111_350,
    ident: "IVWH",
    antenna: LatLon::new(38.855_813_9, -77.015_65),
    course_true_deg: 135.5,
    width_deg: 6.0,
};

impl Listed {
    /// An aeroplane on this course's way in, `out_nm` out and about `aside_deg` to the left of
    /// it as seen from the antenna, with the localizer on its needle.
    pub(super) fn followed(&self, out_nm: f64, aside_deg: f64) -> Flown {
        let back = self.course_true_deg + 180.0;
        let start = self.antenna.moved(back + aside_deg, out_nm);
        let mut flown = Flown::at(start, self.course_true_deg);
        flown.runway = Some(RunwayInUse {
            threshold: Geodetic::from_degrees(self.antenna.lat_deg, self.antenna.lon_deg, 0.0),
            true_course_rad: self.course_true_deg.to_radians(),
        });
        let tune = RadioCommand::Active(TunerId::Nav(0), self.khz);
        flown.send(Command::Radio(tune));
        flown.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
        flown.fly(1.0);
        flown
    }

    /// How far to the left of the course `flown` truly is, degrees at the antenna.
    pub(super) fn left_deg(&self, flown: &Flown) -> f64 {
        let antenna = Geodetic::from_degrees(self.antenna.lat_deg, self.antenna.lon_deg, 0.0);
        let way = geodetic_to_ecef(&flown.position()) - geodetic_to_ecef(&antenna);
        let ned = LocalFrame::at(&antenna).ecef_to_ned_vector(way);
        wrap_180(ned.y.atan2(ned.x).to_degrees() - self.course_true_deg - 180.0)
    }
}

/// The needle points to the course and is full over at its edge.
#[test]
fn the_needle_of_a_localizer_is_as_wide_as_its_listed_course() {
    for listed in [NEWARK, WASHINGTON] {
        for aside_deg in [-1.6, -0.5, 0.5, 1.6] {
            let flown = listed.followed(8.0, aside_deg);
            let suite = &flown.deck.suite;
            assert_eq!(suite.sensed.nav[0].as_ref().unwrap().ident, listed.ident);
            let needle = suite.nav.cdi.right.unwrap();
            let left_deg = listed.left_deg(&flown);
            assert!((left_deg - aside_deg).abs() < 0.4, "{left_deg}");
            let due = left_deg / (listed.width_deg / 2.0);
            assert!(
                (needle - due).abs() < 0.001,
                "{}: {needle} of full scale and not {due}, {left_deg} degrees off",
                listed.ident
            );
        }
    }
}
