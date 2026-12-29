//! A course beside the plan where that has procedures (190-01004-03 Rev. P, sec. 4.3.5 and 17).

use std::vec;

use sim3x_avionics::demo::{Procedure, point};
use sim3x_avionics::legs::{Code, Fix, Given, Leg};
use sim3x_avionics::navdata::{ApproachGuidance, ProcedureHead, ProcedureLeg};
use sim3x_navigator::{Beside, ParallelEnd, ParallelLimit, ParallelTouch};

use super::*;

/// How far beside the plan the course lies in these tests, nautical miles.
const BESIDE_NM: f64 = 4.0;

/// An arrival at the field from the west, coded as a database has it.
fn arrival() -> Procedure {
    let to = |ident, code, nm| {
        let point = point(ident, PointKind::Fix, 270.0, nm);
        let fix = Fix {
            ident: point.ident,
            at: point.at,
        };
        let given = Given {
            fix: Some(fix),
            ..Given::default()
        };
        ProcedureLeg {
            leg: Leg::coded(code, &given).unwrap(),
            point: Some(point),
        }
    };
    let legs = vec![to("DELTA", Code::If, 18.0), to("ECHOO", Code::Tf, 8.0)];
    Procedure {
        airport: "KTST".to_owned(),
        head: ProcedureHead {
            key: "COMES2".to_owned(),
            title: "COMES2".to_owned(),
            kind: Kind::Arrival,
            runway: None,
            guidance: ApproachGuidance::Lnav,
            also: Vec::new(),
            transitions: vec![],
        },
        ways: vec![(None, legs)],
    }
}

impl Planning {
    /// The aircraft is where the plan's leg `index` begins, and has its course beside the plan
    /// by the page of the unit.
    fn begin_beside(&mut self, index: usize) {
        let from = self.flown().plan.legs[index - 1].place().unwrap();
        self.bench.readings.navigator.fix.as_mut().unwrap().at = from;
        self.display(PlanCommand::ActivateLeg(index)).unwrap();
        self.touch(Touch::Back);
        self.touch(Touch::Home(HomeKey::FlightPlan));
        self.open_parallel();
        self.enter_miles(&[4]);
        self.plan(PlanTouch::Parallel(ParallelTouch::Activate));
        assert!(self.flown().parallel().is_some());
    }

    /// What the unit is told of the end of that course, once it is close.
    fn end_of_course(&self) -> Option<ParallelEnd> {
        match self.bench.told.navigator.plan.unwrap().beside {
            Beside::Flown(end) => end,
            _ => None,
        }
    }

    /// How far the course that the needle shows lies to the right of the plan's leg `index`.
    fn course_nm(&self, index: usize) -> f64 {
        let ends = [index - 1, index].map(|place| self.flown().plan.legs[place].place().unwrap());
        let at = self.at();
        let right_nm = at.about(ends[0], ends[0].course_deg(ends[1])).across_nm;
        right_nm - self.needle_nm()
    }

    fn needle_nm(&self) -> f64 {
        self.flown().guidance.unwrap().across_nm.unwrap()
    }
}

#[test]
fn an_arrival_loaded_at_the_navigator_is_flown_beside_to_its_end() {
    let mut planning = Planning::with(&["ALPHA", "KTST"]);
    planning.world.procedures = vec![arrival()];
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::Procedures));
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Arrival));
    planning.select(SelectionKey::Procedure);
    planning.procedure(ProcedureTouch::Choose(0));
    planning.select(SelectionKey::Load);
    assert_eq!(planning.idents(), ["ALPHA", "DELTA", "ECHOO", "KTST"]);
    planning.begin_beside(1);
    for index in 1..4 {
        planning.fly_until(|planning| planning.flown().active_index() == Some(index));
        for _ in 0..200 {
            planning.fly_a_step();
        }
        let (course_nm, needle_nm) = (planning.course_nm(index), planning.needle_nm());
        assert!((course_nm - BESIDE_NM).abs() < 0.05, "{index}: {course_nm}");
        // On the first leg it is still on its way there.
        assert!(index == 1 || needle_nm.abs() < 0.3, "{index}: {needle_nm}");
        assert_eq!(planning.end_of_course(), None, "{index}");
    }
}

/// Behind ALPHA, at which the approach begins, the plan itself is flown.
#[test]
fn such_a_course_ends_abeam_the_fix_at_which_an_approach_begins() {
    let mut planning = Planning::with(&["CHARL", "KTST"]);
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::Procedures));
    planning.choose_approach(Some(1));
    planning.select(SelectionKey::Load);
    assert_eq!(planning.idents()[1..4], ["KTST", "ALPHA", "INTER"]);
    planning.begin_beside(2);
    planning.fly_until(|planning| planning.end_of_course().is_some());
    let end = planning.end_of_course().unwrap();
    assert_eq!(end.limit, Some(ParallelLimit::Approach));
    let course_nm = planning.course_nm(2);
    assert!((course_nm - BESIDE_NM).abs() < 0.05, "{course_nm}");
    planning.fly_until(|planning| planning.flown().active_index() == Some(3));
    assert_eq!(planning.flown().parallel(), None);
    assert_eq!(planning.flies_to(), "INTER");
}
