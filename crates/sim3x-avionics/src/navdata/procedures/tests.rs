//! What an approach is flown on.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::{ApproachGuidance, FixRole, ProcedureHead, ProcedureKind, ProcedureLeg, final_course};
use crate::demo::{World, point};
use crate::navdata::{Airport, NavDb, PointKind};

fn head(title: &str, runway: Option<&str>, guidance: ApproachGuidance) -> ProcedureHead {
    ProcedureHead {
        key: String::new(),
        title: title.to_owned(),
        kind: ProcedureKind::Approach,
        runway: runway.map(ToOwned::to_owned),
        guidance,
        transitions: Vec::new(),
    }
}

fn field() -> Airport {
    World::country().airport("KTST").unwrap()
}

fn over(kind: PointKind, khz: Option<u32>, role: FixRole) -> ProcedureLeg {
    let mut point = point("AID", kind, 270.0, 6.0);
    point.khz = khz;
    ProcedureLeg::to(point, role)
}

#[test]
fn an_approach_names_the_aid_it_is_flown_on() {
    use ApproachGuidance::{Ils, Lnav, Localizer, Ndb, Vor};
    let vor = [over(PointKind::Vor, Some(113_400), FixRole::Final)];
    let ndb = [over(PointKind::Ndb, Some(344), FixRole::Final)];
    let localizer = Some(("ILS 09".to_owned(), 110_300));
    let cases: [(_, &[ProcedureLeg], _); 9] = [
        (head("ILS 09", Some("09"), Ils), &[], localizer.clone()),
        (
            head("LOC 09", Some("09"), Localizer),
            &[],
            localizer.clone(),
        ),
        // On the back of the localizer of the other direction.
        (head("LOC BC 27", Some("27"), Localizer), &[], localizer),
        // The localizer of the other direction is none for a straight course.
        (head("LDA 27", Some("27"), Localizer), &[], None),
        (head("LOC-A", None, Localizer), &[], None),
        (
            head("VOR-A", None, Vor),
            &vor,
            Some(("VOR AID".to_owned(), 113_400)),
        ),
        (head("VOR 09", Some("09"), Vor), &[], None),
        (head("NDB 09", Some("09"), Ndb), &ndb, None),
        (head("RNAV 09", Some("09"), Lnav), &vor, None),
    ];
    for (head, legs, aid) in cases {
        assert_eq!(head.aid(&field(), legs), aid, "{}", head.title);
    }
}

#[test]
fn the_final_course_is_from_its_fix_to_the_missed_approach_point() {
    let ends = |legs: Vec<ProcedureLeg>| -> Vec<FixRole> {
        let last = final_course(legs).into_iter();
        last.map(|leg| leg.leg.role).collect()
    };
    let world = World::country();
    for transition in [None, Some("ALPHA")] {
        let whole = world.procedure("KTST", "I09", transition);
        assert_eq!(ends(whole), [FixRole::Final, FixRole::MissedApproachPoint]);
    }
    // One that steps down on the way is flown over its steps too.
    let steps = [
        FixRole::Final,
        FixRole::Enroute,
        FixRole::MissedApproachPoint,
    ];
    let stepped = steps.map(|role| over(PointKind::Fix, None, role));
    assert_eq!(ends(stepped.to_vec()), steps);
    assert!(ends([over(PointKind::Fix, None, FixRole::Enroute)].to_vec()).is_empty());
}
