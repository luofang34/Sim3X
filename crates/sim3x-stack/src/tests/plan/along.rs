//! Points along the plan (190-01004-03 Rev. P, sec. 4.2.1.4).

use std::string::String;
use std::vec;

use sim3x_avionics::demo::Procedure;
use sim3x_avionics::legs::{Code, Given, Leg};
use sim3x_avionics::navdata::{ApproachGuidance, ProcedureHead, ProcedureKind, ProcedureLeg};
use sim3x_navigator::PlanRow;

use super::*;

impl Planning {
    pub(super) fn put(&mut self, place: usize, turns: bool, digits: &[u8]) {
        self.show(place);
        self.plan(PlanTouch::Waypoint(WaypointKey::AlongTrack));
        if turns {
            self.plan(PlanTouch::Mode);
        }
        for digit in digits {
            self.touch(Touch::Digit(*digit));
        }
        self.touch(Touch::Enter);
    }

    /// What the rows of the list are called, those outside the window too.
    fn rows(&self) -> Vec<String> {
        let rows = self.all_rows().into_iter();
        rows.map(|row| row.ident.as_str().to_owned()).collect()
    }

    fn all_rows(&self) -> Vec<PlanRow> {
        let plan = self.bench.told.navigator.plan.unwrap();
        plan.rows.into_iter().flatten().collect()
    }
}

/// ALPHA, BRAVO and CHARL lie 5 and 10 miles apart.
#[test]
fn a_point_along_the_plan_stands_on_both_screens() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "CHARL"]);
    planning.put(1, false, &[4]);
    planning.put(2, true, &[3]);
    let all = ["ALPHA", "BRAVO -4", "BRAVO", "BRAVO +3", "CHARL"];
    assert_eq!(planning.rows(), all);
    let idents = ["ALPHA", "BRAVO-4", "BRAVO", "BRAVO+3", "CHARL"];
    assert_eq!(planning.idents(), idents);
    let row = planning.all_rows()[1];
    assert_eq!(row.kind, RowKind::AlongTrack);
    assert_eq!(row.name.as_str(), "4.0 NM Before BRAVO");
    assert_eq!(planning.view().notice, None);

    // One is not farther away than the next point, and lies on the plan.
    for (place, turns, digits) in [(4, true, &[3][..]), (2, true, &[1, 2])] {
        planning.put(place, turns, digits);
        assert_eq!(planning.view().notice, Some(Notice::NotPossible));
        assert_eq!(planning.rows(), all);
    }

    planning.show(1);
    planning.plan(PlanTouch::Waypoint(WaypointKey::Remove));
    planning.plan(PlanTouch::Accept);
    assert_eq!(planning.rows(), ["ALPHA", "BRAVO", "BRAVO +3", "CHARL"]);
}

/// A departure whose only leg ends at the radial 211 of a station, where the variation is eleven
/// degrees to the west.
fn to_a_radial() -> Procedure {
    let given = Given {
        course_deg: Some(60.0),
        station: Some(FIELD.moved(90.0, 12.0)),
        bearing_deg: Some(200.0),
        ..Given::default()
    };
    let leg = ProcedureLeg {
        leg: Leg::coded(Code::Cr, &given).unwrap(),
        point: None,
    };
    Procedure {
        airport: "KTST".into(),
        head: ProcedureHead {
            key: "EAST1".into(),
            title: "EAST1".into(),
            kind: ProcedureKind::Departure,
            runway: Some("09".into()),
            guidance: ApproachGuidance::Visual,
            also: Vec::new(),
            transitions: Vec::new(),
        },
        ways: vec![(None, vec![leg])],
    }
}

/// The name of such a leg has a sign and figures too.
#[test]
fn only_a_point_along_the_plan_has_a_gap_in_its_name() {
    let mut planning = Planning::with(&["KTST", "ALPHA"]);
    planning.world.procedures = vec![to_a_radial()];
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "EAST1".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    planning.step();
    let rows = planning.rows();
    assert!(rows.iter().any(|name| name == "R-211"), "{rows:?}");
}
