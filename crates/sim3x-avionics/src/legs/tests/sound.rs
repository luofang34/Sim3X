//! What a file or a network may bring as a leg, and what of it can be flown.

use crate::earth::LatLon;
use crate::legs::{Code, End, Fix, Leg, LegSpeed, Length, Path, SpeedKind};
use crate::navdata::AltitudeLimit;

use super::codes::given;
use super::fix;

/// What is damaged, on which leg, and how.
type Damage = (&'static str, Code, fn(&mut Leg));

const NOWHERE: LatLon = LatLon::new(f64::NAN, -76.0);

fn of(code: Code) -> Leg {
    Leg::coded(code, &given()).expect("all is given")
}

#[test]
fn every_published_kind_can_be_flown() {
    for code in Code::ALL {
        assert!(of(code).is_sound(), "{}", code.letters());
    }
}

/// None of these can come out of one of the functions that make a leg.
#[test]
fn a_damaged_leg_is_found_out() {
    let damaged: [Damage; 17] = [
        ("a place", Code::Tf, |leg| leg.fix = Some(fix("X", NOWHERE))),
        ("no fix to go to", Code::Df, |leg| leg.fix = None),
        ("no fix to begin at", Code::Fm, |leg| leg.fix = None),
        ("no fix at its end", Code::Ca, |leg| leg.end = End::Fix),
        ("a course", Code::Cf, |leg| {
            leg.path = *Leg::course(fix("X", LatLon::new(1.0, 1.0)), f64::NAN).path();
        }),
        ("a heading", Code::Vm, |leg| {
            leg.path = Path::Heading { deg: f64::INFINITY };
        }),
        ("a centre", Code::Rf, |leg| {
            if let Path::Arc { centre, .. } = &mut leg.path {
                *centre = NOWHERE;
            }
        }),
        ("a hold without a fix", Code::Hm, |leg| leg.fix = None),
        ("a hold's course", Code::Hm, |leg| {
            if let Path::Hold { inbound_deg, .. } = &mut leg.path {
                *inbound_deg = f64::NAN;
            }
        }),
        ("a hold's time", Code::Hf, |leg| {
            length(leg, Length::Time(-1.0))
        }),
        ("a hold's length", Code::Ha, |leg| {
            length(leg, Length::Distance(f64::MAX));
        }),
        ("the room of a turn back", Code::Pi, |leg| {
            if let Path::Reversal { within_nm, .. } = &mut leg.path {
                *within_nm = f64::NAN;
            }
        }),
        ("the end's altitude", Code::Va, |leg| {
            leg.end = End::Altitude(f64::NAN);
        }),
        ("the end's station", Code::Cr, |leg| {
            leg.end = End::Radial {
                station: NOWHERE,
                deg: 1.0,
            };
        }),
        ("the end's distance", Code::Fc, |leg| {
            leg.end = End::Length(-1.0)
        }),
        ("an altitude at the fix", Code::Tf, |leg| {
            leg.altitude = Some(AltitudeLimit::Between(1_000.0, f64::NAN));
        }),
        ("a speed at the fix", Code::Tf, |leg| {
            leg.speed = Some(LegSpeed {
                kt: f64::NAN,
                kind: SpeedKind::At,
            });
        }),
    ];
    for (name, code, damage) in damaged {
        let mut leg = of(code);
        damage(&mut leg);
        assert!(!leg.is_sound(), "{name}: {leg:?}");
    }
}

fn length(leg: &mut Leg, new: Length) {
    if let Path::Hold { length, .. } = &mut leg.path {
        *length = new;
    }
}

#[test]
fn a_leg_leads_to_another_fix_or_straight_to_its_own() {
    let there = LatLon::new(40.0, -75.0);
    let moved = of(Code::Af).at_fix(fix("THERE", there));
    assert_eq!(moved.code(), Code::Af);
    assert_eq!(moved.fix(), Some(&fix("THERE", there)));
    let hold = of(Code::Hm);
    let straight = hold.clone().straight();
    assert_eq!((straight.code(), straight.fix()), (Code::Tf, hold.fix()));
    assert_eq!(
        straight.ends_at().map(|Fix { at, .. }| *at),
        hold.fix().map(|fix| fix.at)
    );
}
