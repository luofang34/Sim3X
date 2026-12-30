use flightdeck_map::cifp::CifpDatabase;
use sim3x_avionics::navdata::AltitudeLimit::{At, AtOrAbove, AtOrBelow, Between};
use sim3x_avionics::navdata::FixRole::{Enroute, Final, Initial, Missed, MissedApproachPoint};
use sim3x_avionics::navdata::{AltitudeLimit, ApproachGuidance, FixRole, PointKind, ProcedureKind};

use super::{ProcedureText, Procedures};
use crate::fixtures::{delaware_pack, published_text};

fn wilmington(text: Option<ProcedureText>) -> Procedures {
    let pack = CifpDatabase::from_bytes(delaware_pack()).expect("the fixture is a pack");
    Procedures::new(pack, text)
}

type Flown = Vec<(String, Option<AltitudeLimit>, FixRole)>;

fn flown(key: &str, transition: Option<&str>) -> Flown {
    let steps = wilmington(None).steps("KILG", key, transition);
    let fix = |step: super::Step| (step.ident, step.limit, step.role);
    steps.into_iter().map(fix).collect()
}

fn fixes(expected: &[(&str, Option<AltitudeLimit>, FixRole)]) -> Flown {
    let fix = |(ident, limit, role): &(&str, _, _)| ((*ident).to_owned(), *limit, *role);
    expected.iter().map(fix).collect()
}

#[test]
fn an_approach_without_a_transition_is_its_final_segment_and_missed_approach() {
    assert_eq!(
        flown("I01", None),
        fixes(&[
            ("ZEMAR", Some(AtOrAbove(1_900.0)), Enroute),
            ("HADIN", Some(AtOrAbove(1_900.0)), Final),
            ("CASTL", Some(AtOrAbove(580.0)), Enroute),
            ("RW01", Some(At(128.0)), MissedApproachPoint),
            ("HADIN", Some(AtOrAbove(2_000.0)), Missed),
        ])
    );
}

#[test]
fn a_transition_that_ends_at_the_final_fix_does_not_go_back_for_the_one_before() {
    assert_eq!(
        flown("I01", Some("BAINS"))[..3],
        fixes(&[
            ("BAINS", None, Initial),
            // The way in has a higher minimum there than the final segment.
            ("HADIN", Some(AtOrAbove(2_000.0)), Final),
            ("CASTL", Some(AtOrAbove(580.0)), Enroute),
        ])
    );
}

#[test]
fn a_transition_that_ends_where_the_final_segment_starts_flies_all_of_it() {
    assert_eq!(
        flown("I01", Some("BLARE"))[..3],
        fixes(&[
            ("BLARE", None, Initial),
            ("ZEMAR", Some(AtOrAbove(1_900.0)), Enroute),
            ("HADIN", Some(AtOrAbove(1_900.0)), Final),
        ])
    );
}

#[test]
fn a_missed_approach_from_the_fix_it_is_flown_to_keeps_both() {
    let steps = wilmington(None).steps("KILG", "R01", None);
    let ends: Vec<_> = steps.iter().map(|step| (step.kind, step.role)).collect();
    assert_eq!(
        ends,
        [
            (PointKind::Fix, Final),
            (PointKind::Runway, MissedApproachPoint),
            (PointKind::Runway, Missed),
        ]
    );
}

#[test]
fn what_the_pack_does_not_have_is_no_procedure() {
    assert!(flown("I01", Some("OOD")).is_empty());
    assert!(flown("I19", None).is_empty());
    assert!(
        flown("V34", Some("BAINS")).is_empty(),
        "it has no final segment"
    );
    assert!(wilmington(None).steps("KDOV", "I01", None).is_empty());
    assert!(wilmington(None).heads("KDOV").is_empty());
}

#[test]
fn each_different_runway_end_is_a_procedure() {
    let heads = wilmington(None).heads("KILG");
    let told: Vec<_> = heads
        .iter()
        .map(|head| {
            (
                head.key.as_str(),
                head.title.as_str(),
                head.runway.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            ("JOINN1.RW01", "JOINN1 RW 01, 32", None),
            ("JOINN1.RW09", "JOINN1 RW 09", Some("09")),
            ("ARLFT2", "ARLFT2", Some("27")),
            ("I01", "ILS 01", Some("01")),
            ("R01", "RNAV 01", Some("01")),
        ]
    );
    assert_eq!(heads[0].kind, ProcedureKind::Departure);
    assert_eq!(heads[0].transitions, ["PSB"]);
    assert_eq!(heads[2].kind, ProcedureKind::Arrival);
    assert_eq!(heads[3].transitions, ["BAINS", "BLARE"]);
}

#[test]
fn a_departure_goes_out_and_an_arrival_comes_in() {
    assert_eq!(
        flown("JOINN1.RW09", Some("PSB")),
        fixes(&[
            ("EASTT", None, Enroute),
            ("JOINN", Some(Between(7_000.0, 9_000.0)), Enroute),
            ("OUTER", None, Enroute),
            ("PSB", None, Enroute),
        ])
    );
    assert_eq!(flown("JOINN1.RW01", None)[0].0, "NORTH");
    assert_eq!(
        flown("ARLFT2", Some("BUBBI")),
        fixes(&[
            ("BUBBI", None, Enroute),
            ("ARLFT", Some(AtOrBelow(9_000.0)), Enroute),
            ("ENDER", None, Enroute),
        ])
    );
}

/// The display lists them so (190-01115-00 Rev. Q, "Selecting an Approach"). The navigator has a
/// sign of its own behind the name for those by satellites (190-01004-03 Rev. P, sec. 6.4).
#[test]
fn an_approach_by_satellites_has_no_word_for_them_in_its_name() {
    let procedures = wilmington(None);
    let titles = ["K50", "KILG"].map(|airport| {
        let heads = procedures.heads(airport);
        heads.last().map(|head| head.title.clone())
    });
    let expected = ["RNAV-A", "RNAV 01"].map(|title| Some(title.to_owned()));
    assert_eq!(titles, expected);
}

/// The service levels and the angles of the final approaches are in the text alone.
#[test]
fn an_approach_is_guided_along_as_the_text_has_it() {
    let guidance = |text| {
        let heads = wilmington(text).heads("KILG").into_iter();
        let approaches = heads.filter(|head| head.kind == ProcedureKind::Approach);
        let told = approaches.map(|head| (head.key, head.guidance));
        told.collect::<Vec<_>>()
    };
    let of = |rnav| {
        [
            ("I01".to_owned(), ApproachGuidance::Ils),
            ("R01".to_owned(), rnav),
        ]
    };
    let text = ProcedureText::read(published_text("2611").as_bytes()).expect("a whole text");
    assert_eq!(guidance(None), of(ApproachGuidance::Lnav));
    assert_eq!(guidance(Some(text)), of(ApproachGuidance::Lpv));
}

/// The list has one departure for two runways with the same fixes. Whoever asks for a runway
/// gets the legs of that one.
#[test]
fn a_route_can_be_loaded_for_every_runway_that_it_is_published_for() {
    let procedures = wilmington(None);
    let told = procedures.routes("KILG");
    let told: Vec<_> = told
        .iter()
        .map(|route| (route.ident.as_str(), route.kind, route.runways.join(" ")))
        .collect();
    assert_eq!(
        told,
        [
            (
                "JOINN1",
                ProcedureKind::Departure,
                "RW01 RW09 RW32".to_owned()
            ),
            ("ARLFT2", ProcedureKind::Arrival, "RW27".to_owned()),
        ]
    );
    assert_eq!(procedures.routes("KILG")[0].transitions, ["PSB"]);
    let head = |key: &str| procedures.head_of("KILG", key);
    for listed in procedures.heads("KILG") {
        assert_eq!(head(&listed.key), Some(listed));
    }
    let own = head("JOINN1.RW32").expect("it is for that runway");
    assert_eq!(
        (own.title.as_str(), own.runway.as_deref()),
        ("JOINN1 RW 32", Some("32"))
    );
    assert_eq!(flown("JOINN1.RW32", None)[0].0, "NORTH");
    for none in ["JOINN1", "JOINN1.RW14", "I01.RW01"] {
        assert_eq!(head(none), None, "{none}");
        assert!(flown(none, None).is_empty(), "{none}");
    }
}
