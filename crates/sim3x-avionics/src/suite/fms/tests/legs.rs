//! A plan with legs of every kind: what is known of them before they are flown.

use crate::demo::point;
use crate::earth::LatLon;
use crate::legs::{Code, Given, Leg, Length, Side};
use crate::navdata::{PointKind, ProcedureKind, ProcedureLeg};
use crate::suite::fms::{FlightPlan, PlanLeg};

/// The meridians through two places ten miles apart draw together by this.
const MERIDIANS_DEG: f64 = 0.14;

/// A place about the field.
fn at(course_deg: f64, nm: f64) -> LatLon {
    point("", PointKind::Fix, course_deg, nm).at
}

/// A published leg with the fix `ident` at a place, and with what `given` adds.
pub(super) fn published(code: Code, ident: &str, place: LatLon, given: Given) -> PlanLeg {
    let fix = crate::legs::Fix {
        ident: ident.into(),
        at: place,
    };
    let leg = Leg::coded(
        code,
        &Given {
            fix: Some(fix),
            ..given
        },
    )
    .expect("a leg");
    PlanLeg::published(ProcedureLeg { leg, point: None }, ProcedureKind::Approach)
}

fn course(deg: f64) -> Given {
    Given {
        course_deg: Some(deg),
        turn: Some(Side::Right),
        length: Some(Length::Distance(4.0)),
        altitude_ft: Some(2_000.0),
        ..Given::default()
    }
}

/// The figures of `leg` behind a leg to a place ten miles west of the field.
fn figures(leg: PlanLeg) -> (Option<f64>, Option<f64>) {
    let west = published(Code::If, "WEST", at(270.0, 10.0), Given::default());
    let plan = FlightPlan {
        legs: [west, leg].into(),
        ..FlightPlan::default()
    };
    let figures = plan.figures()[1];
    (figures.course_deg, figures.nm)
}

fn is_about(found: Option<f64>, wanted: Option<f64>) -> bool {
    match (found, wanted) {
        (Some(found), Some(wanted)) => (found - wanted).abs() < 0.1,
        (found, wanted) => found == wanted,
    }
}

#[test]
fn a_leg_has_a_course_and_a_length_where_they_are_known_before_it_is_flown() {
    let field = at(0.0, 0.0);
    let north = Given {
        centre: Some(at(0.0, 10.0)),
        station: Some(at(0.0, 10.0)),
        turn: Some(Side::Left),
        ..Given::default()
    };
    // Round a centre ten miles north of the field, from the west of it to the south.
    let west = at(0.0, 10.0).moved(270.0, 10.0);
    let arc = |code| {
        let from = published(Code::If, "ARC", west, Given::default());
        let round = published(code, "SOUTH", field, north.clone());
        round.figures(from.place(), true)
    };
    for code in [Code::Af, Code::Rf] {
        let found = arc(code);
        assert!(
            is_about(found.course_deg, Some(180.0 - MERIDIANS_DEG)),
            "{found:?}"
        );
        assert!(is_about(found.nm, Some(15.71)), "{found:?}");
    }
    let (east, straight) = (Some(90.0 - MERIDIANS_DEG), Some(10.0));
    for (code, given, course_deg, nm) in [
        (Code::Tf, Given::default(), east, straight),
        (Code::Cf, course(75.0), Some(75.0), straight),
        (Code::Fc, course(75.0), Some(75.0), Some(4.0)),
        (Code::Fm, course(75.0), Some(75.0), None),
        (Code::Ca, course(75.0), Some(75.0), None),
        (Code::Va, course(75.0), Some(75.0), None),
        (Code::Hm, course(75.0), Some(75.0), None),
        (Code::Pi, course(75.0), None, None),
    ] {
        let found = figures(published(code, "FIELD", field, given));
        let is_right = is_about(found.0, course_deg) && is_about(found.1, nm);
        assert!(is_right, "{}: {found:?}", code.letters());
    }
}

#[test]
fn behind_a_leg_that_ends_at_no_place_the_length_counts_on_and_no_course_is_known() {
    let place = |ident, nm| published(Code::Tf, ident, at(270.0, nm), Given::default());
    let climb = published(Code::Ca, "", at(270.0, 9.0), course(90.0));
    let plan = FlightPlan {
        legs: [
            place("WEST", 10.0),
            climb,
            place("FIELD", 0.0),
            place("NEAR", 5.0),
        ]
        .into(),
        ..FlightPlan::default()
    };
    let known = plan.figures();
    assert_eq!((known[1].course_deg, known[1].nm), (Some(90.0), None));
    assert!(known[2].course_deg.is_none() && is_about(known[2].nm, Some(10.0)));
    assert!(is_about(known[3].course_deg, Some(270.0)));
    assert!((plan.length_nm() - 15.0).abs() < 0.1);
}

#[test]
fn several_legs_at_a_point_name_it_once() {
    let place = |code, given| published(code, "WEST", at(270.0, 10.0), given);
    let plan = FlightPlan {
        legs: [
            place(Code::Tf, Given::default()),
            place(Code::Hm, course(90.0)),
            published(Code::Tf, "FIELD", at(0.0, 0.0), Given::default()),
            place(Code::Tf, Given::default()),
        ]
        .into(),
        ..FlightPlan::default()
    };
    let idents: alloc::vec::Vec<_> = plan.points().map(|point| point.ident.as_str()).collect();
    assert_eq!(idents, ["WEST", "FIELD", "WEST"]);
    assert_eq!(plan.title(), "WEST-WEST");
}

#[test]
fn each_leg_is_flown_to_a_point_of_the_plan() {
    let west = |code, given| published(code, "WEST", at(270.0, 10.0), given);
    let field = |code| published(code, "FIELD", at(0.0, 0.0), course(90.0));
    let plan = FlightPlan {
        legs: [
            west(Code::Tf, Given::default()),
            west(Code::Hm, course(90.0)),
            field(Code::Tf),
            // From the field and from where that ends to the west again.
            field(Code::Fa),
            field(Code::Vi),
            west(Code::Tf, Given::default()),
            // The last climb leads to no point.
            field(Code::Ca),
        ]
        .into(),
        ..FlightPlan::default()
    };
    let idents: alloc::vec::Vec<_> = plan.points().map(|point| point.ident.as_str()).collect();
    assert_eq!(idents, ["WEST", "FIELD", "WEST"]);
    let flown_to: alloc::vec::Vec<_> = (0..8).map(|leg| plan.point_flown_to(leg)).collect();
    let expected = [
        Some(0),
        Some(0),
        Some(1),
        Some(2),
        Some(2),
        Some(2),
        None,
        None,
    ];
    assert_eq!(flown_to, expected);
}
