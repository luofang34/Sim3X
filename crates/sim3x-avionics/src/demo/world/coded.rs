//! Procedures given whole, and approaches with legs of many kinds: a hold, a procedure turn
//! or an arc to begin them, and a climb, a heading and another hold to miss them.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{CROSSING_FT, DESCENT_DEG, point};
use crate::demo::{FIELD, FIELD_FT};
use crate::legs::{Code, Fix, Given, Leg, Length, Side};
use crate::navdata::{
    AltitudeLimit, ApproachGuidance, FixRole, PointKind, ProcedureHead, ProcedureKind, ProcedureLeg,
};

/// The course of the runway.
const INBOUND_DEG: f64 = 90.0;

/// A procedure of an airport, with every way through it.
#[derive(Debug, Clone, PartialEq)]
pub struct Procedure {
    /// The airport's identifier.
    pub airport: String,
    /// What a pilot chooses it by.
    pub head: ProcedureHead,
    /// Its legs from each transition, and without one.
    pub ways: Vec<(Option<String>, Vec<ProcedureLeg>)>,
}

/// A place: its identifier, and its true bearing and distance from the airport.
type Place = (&'static str, f64, f64);

const INTER: Place = ("INTER", 270.0, 12.0);
const FINAL: Place = ("FINAL", 270.0, 6.5);
const STEPD: Place = ("STEPD", 270.0, 3.5);
const RUNWAY: Place = ("RW09", 270.0, 0.5);
const NORTH: Place = ("NORTH", 315.0, 12.0);
const MISSN: Place = ("MISSN", 59.0, 11.7);

/// A leg published as `code` that ends at `place`, or goes by it.
fn leg(code: Code, place: Option<Place>, role: FixRole, given: Given) -> Option<ProcedureLeg> {
    let point = place.map(|(ident, course_deg, nm)| {
        let kind = if ident.starts_with("RW") {
            PointKind::Runway
        } else {
            PointKind::Fix
        };
        point(ident, kind, course_deg, nm)
    });
    let fix = point.as_ref().map(|point| Fix {
        ident: point.ident.clone(),
        at: point.at,
    });
    let mut leg = Leg::coded(code, &Given { fix, ..given }).ok()?;
    leg.role = role;
    Some(ProcedureLeg { leg, point })
}

fn along(course_deg: f64) -> Given {
    Given {
        course_deg: Some(course_deg),
        ..Given::default()
    }
}

fn with_turn(course_deg: f64, turn: Side, nm: f64) -> Given {
    Given {
        turn: Some(turn),
        length: Some(Length::Distance(nm)),
        ..along(course_deg)
    }
}

fn above(leg: Option<ProcedureLeg>, feet: f64) -> Option<ProcedureLeg> {
    leg.map(|mut leg| {
        leg.leg.altitude = Some(AltitudeLimit::AtOrAbove(feet));
        leg
    })
}

/// From the final approach fix to the hold behind the missed approach.
fn last_part() -> Vec<ProcedureLeg> {
    let climb = Given {
        altitude_ft: Some(600.0),
        ..along(INBOUND_DEG)
    };
    let to_the_north = Given {
        turn: Some(Side::Left),
        ..along(0.0)
    };
    let (point, missed) = (FixRole::MissedApproachPoint, FixRole::Missed);
    let at_point = leg(Code::Tf, Some(RUNWAY), point, Given::default());
    let at_point = at_point.map(|mut at_point| {
        at_point.leg.overfly = true;
        at_point.leg.angle_deg = Some(-DESCENT_DEG);
        at_point
    });
    let legs = [
        above(
            leg(Code::Cf, Some(FINAL), FixRole::Final, along(INBOUND_DEG)),
            1_800.0,
        ),
        above(
            leg(Code::Tf, Some(STEPD), FixRole::Enroute, Given::default()),
            900.0,
        ),
        above(at_point, FIELD_FT + CROSSING_FT),
        leg(Code::Ca, None, missed, climb),
        leg(Code::Vi, None, missed, to_the_north),
        above(
            leg(Code::Cf, Some(MISSN), missed, along(INBOUND_DEG)),
            2_000.0,
        ),
        above(
            leg(
                Code::Hm,
                Some(MISSN),
                missed,
                with_turn(240.0, Side::Right, 4.0),
            ),
            2_000.0,
        ),
    ];
    legs.into_iter().flatten().collect()
}

/// The ways to the final approach fix, each by the name of its transition.
fn ways_in() -> [(Option<Place>, Vec<ProcedureLeg>); 4] {
    let start = |place| {
        above(
            leg(Code::If, Some(place), FixRole::Initial, Given::default()),
            2_000.0,
        )
    };
    let on_the_way =
        |code, place, given| above(leg(code, Some(place), FixRole::Enroute, given), 2_000.0);
    let round = on_the_way(Code::Hf, INTER, with_turn(INBOUND_DEG, Side::Right, 4.0));
    let turn = on_the_way(Code::Pi, FINAL, with_turn(225.0, Side::Right, 10.0));
    let about_the_field = Given {
        station: Some(FIELD),
        turn: Some(Side::Left),
        ..Given::default()
    };
    let arc = on_the_way(Code::Af, INTER, about_the_field);
    let way = |legs: [Option<ProcedureLeg>; 2]| legs.into_iter().flatten().collect();
    [
        (None, way([start(INTER), None])),
        (Some(INTER), way([start(INTER), round])),
        (Some(FINAL), way([start(FINAL), turn])),
        (Some(NORTH), way([start(NORTH), arc])),
    ]
}

/// The approaches to the runway of the airport: by its instrument landing system, and by
/// satellite.
pub(super) fn approaches() -> Vec<Procedure> {
    let of = |key: &str, title: &str, guidance| Procedure {
        airport: "KTST".to_owned(),
        head: ProcedureHead {
            key: key.to_owned(),
            title: title.to_owned(),
            kind: ProcedureKind::Approach,
            runway: Some("09".to_owned()),
            guidance,
            transitions: [INTER, FINAL, NORTH]
                .map(|(ident, ..)| ident.to_owned())
                .into(),
        },
        ways: ways_in()
            .into_iter()
            .map(|(place, mut legs)| {
                legs.extend(last_part());
                (place.map(|(ident, ..)| ident.to_owned()), legs)
            })
            .collect(),
    };
    vec![
        of("I09Y", "ILS Y 09", ApproachGuidance::Ils),
        of("R09Y", "RNAV Y 09", ApproachGuidance::Lpv),
    ]
}
