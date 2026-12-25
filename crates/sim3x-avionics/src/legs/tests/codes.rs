//! Every kind of leg is made from what is published for it, and from nothing less.

use crate::earth::LatLon;
use crate::legs::{About, Code, End, Given, Leg, LegFault, Length, Path, Side};

use super::fix;

pub(super) fn given() -> Given {
    Given {
        fix: Some(fix("ABCDE", LatLon::new(39.0, -76.0))),
        course_deg: Some(123.0),
        turn: Some(Side::Left),
        length: Some(Length::Distance(4.0)),
        station: Some(LatLon::new(39.1, -76.1)),
        outbound: false,
        bearing_deg: Some(45.0),
        centre: Some(LatLon::new(39.2, -76.2)),
        altitude_ft: Some(1_500.0),
    }
}

#[test]
fn each_kind_gives_its_letters_back() {
    for code in Code::ALL {
        let leg = Leg::coded(code, &given()).expect("all is given");
        assert_eq!(leg.code(), code);
        assert_eq!(Code::of(code.letters()), Some(code));
    }
    assert_eq!(Code::of("XX"), None);
}

/// All there is but what `fault` names.
fn without(fault: LegFault) -> Given {
    let mut given = given();
    match fault {
        LegFault::Fix => given.fix = None,
        LegFault::Course => given.course_deg = None,
        LegFault::Turn => given.turn = None,
        LegFault::Length => given.length = None,
        LegFault::Station => given.station = None,
        LegFault::Bearing => given.bearing_deg = None,
        LegFault::Centre => given.centre = None,
        LegFault::Altitude => given.altitude_ft = None,
    }
    given
}

/// What a leg of a kind cannot be made without.
const fn needs(code: Code) -> &'static [LegFault] {
    use LegFault as F;
    match code {
        Code::If | Code::Tf | Code::Df => &[F::Fix],
        Code::Cf | Code::Fm => &[F::Fix, F::Course],
        Code::Ci | Code::Vi | Code::Vm => &[F::Course],
        Code::Ca | Code::Va => &[F::Course, F::Altitude],
        Code::Cd | Code::Vd => &[F::Course, F::Length, F::Station],
        Code::Cr | Code::Vr => &[F::Course, F::Station, F::Bearing],
        Code::Fa => &[F::Fix, F::Course, F::Altitude],
        Code::Fc => &[F::Fix, F::Course, F::Length],
        Code::Fd => &[F::Fix, F::Course, F::Length, F::Station],
        Code::Af => &[F::Fix, F::Turn, F::Station],
        Code::Rf => &[F::Fix, F::Turn, F::Centre],
        Code::Ha => &[F::Fix, F::Course, F::Turn, F::Length, F::Altitude],
        Code::Hf | Code::Hm | Code::Pi => &[F::Fix, F::Course, F::Turn, F::Length],
    }
}

#[test]
fn each_kind_names_what_it_lacks() {
    const ALL: [LegFault; 8] = [
        LegFault::Fix,
        LegFault::Course,
        LegFault::Turn,
        LegFault::Length,
        LegFault::Station,
        LegFault::Bearing,
        LegFault::Centre,
        LegFault::Altitude,
    ];
    for code in Code::ALL {
        for fault in ALL {
            let made = Leg::coded(code, &without(fault)).map(|leg| leg.code());
            let needed = needs(code).contains(&fault);
            let wanted = if needed { Err(fault) } else { Ok(code) };
            assert_eq!(made, wanted, "{} without {fault:?}", code.letters());
        }
    }
}

#[test]
fn a_time_is_no_distance() {
    let timed = Given {
        length: Some(Length::Time(60.0)),
        ..given()
    };
    for code in [Code::Cd, Code::Fc, Code::Fd, Code::Vd, Code::Pi] {
        assert_eq!(Leg::coded(code, &timed), Err(LegFault::Length));
    }
    let hold = Leg::coded(Code::Hm, &timed).expect("a hold may be timed");
    let Path::Hold { length, .. } = hold.path() else {
        panic!("not a hold: {hold:?}");
    };
    assert_eq!(*length, Length::Time(60.0));
}

#[test]
fn a_distance_leg_ends_where_its_length_says() {
    let leg = Leg::coded(Code::Vd, &given()).expect("a leg");
    let station = LatLon::new(39.1, -76.1);
    assert_eq!(
        *leg.end(),
        End::Distance {
            station,
            nm: 4.0,
            outbound: false
        }
    );
}

#[test]
fn an_arc_goes_round_its_station_or_its_centre() {
    for (code, wanted, at) in [
        (Code::Af, About::Station, LatLon::new(39.1, -76.1)),
        (Code::Rf, About::Point, LatLon::new(39.2, -76.2)),
    ] {
        let leg = Leg::coded(code, &given()).expect("a leg");
        let Path::Arc { about, centre, .. } = *leg.path() else {
            panic!("not an arc: {leg:?}");
        };
        assert_eq!((about, centre), (wanted, at));
        // Its turn is that of the arc, not one onto it.
        assert_eq!(leg.turn, None);
    }
}
